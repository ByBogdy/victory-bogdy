// SPDX-License-Identifier: GPL-3.0-or-later
//! VIctory Bogdy launcher: lists the project's GitHub releases, installs one
//! after checking its SHA-256 against GitHub's own digest and its build
//! manifest, keeps the F1 menu's settings file, and starts the release's own
//! PowerShell launcher. It never ships or downloads game files.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Emitter};

const REPO: &str = "ByBogdy/victory-bogdy";
const DISCORD: &str = "https://discord.gg/Q2qbVBvW9c";
const GITHUB: &str = "https://github.com/ByBogdy/victory-bogdy";
const USER_AGENT: &str = "VIctoryBogdyLauncher/0.1";
const LAUNCHER_VERSION: &str = env!("CARGO_PKG_VERSION");

/// The F1 menu's keys and values, exactly as `scripts/PLAY_AMD.ps1` accepts them.
const MENU_ALLOWED: &[(&str, &[&str])] = &[
    ("VICTORY_MENU_PICTURE", &["series-s-fsr", "series-s", "1080p-to-1440p", "native-1440p", "series-x", "1080p-fsr"]),
    ("VICTORY_MENU_FSR_QUALITY", &["quality", "balanced", "performance"]),
    ("VICTORY_MENU_FRAMEGEN", &["0", "2"]),
    ("VICTORY_FPS_LINE", &["0", "1"]),
    ("VICTORY_PANEL", &["0", "1"]),
    ("VICTORY_FULLSCREEN", &["", "1"]),
    ("VICTORY_MOUSE_CAPTURE", &["", "1"]),
    ("VICTORY_IME_ENGLISH", &["", "1"]),
    ("VICTORY_DISCORD_PRESENCE", &["", "0"]),
    ("VICTORY_ANISOTROPY", &["", "16"]),
];

fn local_app_data() -> Result<PathBuf, String> {
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from).ok_or_else(|| "LOCALAPPDATA is not set".into())
}
fn launcher_dir() -> Result<PathBuf, String> {
    Ok(local_app_data()?.join("VIctoryBogdy").join("launcher"))
}
fn versions_dir() -> Result<PathBuf, String> {
    Ok(launcher_dir()?.join("versions"))
}
fn settings_file() -> Result<PathBuf, String> {
    Ok(local_app_data()?.join("VIctoryBogdy").join("amd-settings.txt"))
}
fn config_file() -> Result<PathBuf, String> {
    Ok(launcher_dir()?.join("config.json"))
}
fn default_tables() -> Result<PathBuf, String> {
    Ok(local_app_data()?.join("VIctoryBogdy").join("providers").join("format-tables").join("bcpack-tables.bin"))
}

/// A release tag such as `v0.2.0-beta.9`: digits, dots, one dash part of letters, digits and dots.
fn valid_tag(tag: &str) -> bool {
    let Some(rest) = tag.strip_prefix('v') else { return false };
    let (core, pre) = match rest.split_once('-') {
        Some((c, p)) => (c, Some(p)),
        None => (rest, None),
    };
    let parts: Vec<&str> = core.split('.').collect();
    parts.len() == 3
        && parts.iter().all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()))
        && pre.is_none_or(|p| !p.is_empty() && p.len() <= 32 && p.chars().all(|c| c.is_ascii_alphanumeric() || c == '.'))
        && tag.len() <= 48
}

#[derive(Serialize, Deserialize, Default, Clone)]
#[serde(default)]
pub struct Config {
    game_dir: String,
    tables_path: String,
    selected: String,
    skip_preparation: bool,
    texture_room: u32,
    texture_reserve_mb: u32,
    /// A named comparison set of the version's own launcher script
    /// (`-Experiment`); empty: none.
    experiment: String,
    /// Ray tracing (experimental, off by default): the version's `rt-lite`
    /// set, over the test mode above.
    ray_tracing: bool,
    /// Ray tracing starts prepared so far, by version (kept by the launcher,
    /// not by the settings page).
    rt_prepared: BTreeMap<String, u32>,
}

/// The comparison set the ray tracing option starts.
const RT_SET: &str = "rt-lite";
/// Ray tracing starts that prepare first, whatever "skip preparation" says:
/// the first prepares the set's shaders, the second the ray tracing
/// pipelines the first run recorded (a run without the set never makes them).
const RT_PREPARED_STARTS: u32 = 2;

/// The release script's arguments for a picture of the F1 menu (or the launcher).
fn picture_args(picture: &str, script_text: &str) -> Vec<String> {
    let mut args = picture_args_only(picture, script_text);
    // A script that can start without PC FSR when AMD's SDK is missing, instead of stopping.
    if script_text.contains("FsrFallback") && args.iter().any(|a| a == "-FsrFrameGeneration") {
        args.push("-FsrFallback".to_string());
    }
    args
}

fn picture_args_only(picture: &str, script_text: &str) -> Vec<String> {
    let v = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<String>>();
    match picture {
        // The 1080p scene upscaled to 1440p by AMD FSR (frame generation as saved: VICTORY_MENU_FRAMEGEN).
        "1080p-fsr" if script_text.contains("'1080p-fsr'") => {
            v(&["-Console", "series-x", "-Picture", "1080p-fsr", "-FsrFrameGeneration", "-FrameGenerationStartOff"])
        }
        // An older script: the Series X default.
        "1080p-fsr" => v(&["-Console", "series-x"]),
        "1080p-to-1440p" | "native-1440p" if script_text.contains("'1080p-to-1440p'") => {
            v(&["-Console", "series-x", "-Picture", picture])
        }
        "series-x" | "1080p-to-1440p" | "native-1440p" => v(&["-Console", "series-x"]),
        "series-s" => v(&["-Console", "series-s"]),
        _ => v(&["-Console", "series-s", "-FsrFrameGeneration", "-FrameGenerationStartOff"]),
    }
}

/// What a start adds after its picture: preparation and comparison set.
/// Returns the arguments and whether it is a ray tracing start that prepares.
fn mode_args(config: &Config, tag: &str, script_text: &str) -> (Vec<String>, bool) {
    let sets = experiments_of(script_text);
    let rt = config.ray_tracing && sets.iter().any(|s| s == RT_SET);
    // A script that prepares with the start's own set (PLAY_AMD.ps1 -> PREPARE_AMD.ps1 -RuntimeSwitches).
    let prepares_set = script_text.contains("RuntimeSwitches");
    let rt_prepare = rt && prepares_set && config.rt_prepared.get(tag).copied().unwrap_or(0) < RT_PREPARED_STARTS;
    let mut args = Vec::new();
    if config.skip_preparation && !rt_prepare {
        args.push("-SkipPreparation".to_string());
    }
    if rt {
        // Ray tracing wins over the test mode.
        args.extend(["-Experiment".to_string(), RT_SET.to_string()]);
    } else if !config.experiment.is_empty() && sets.contains(&config.experiment) {
        // Only a set this version's own script names: anything else is dropped.
        args.extend(["-Experiment".to_string(), config.experiment.clone()]);
    }
    (args, rt_prepare)
}

/// The `-Experiment` names a version's `scripts/PLAY_AMD.ps1` accepts (its
/// `ValidateSet`), without `none`; empty for versions that have none.
fn experiments_of(script: &str) -> Vec<String> {
    let Some(at) = script.find("[string]$Experiment") else { return Vec::new() };
    let head = &script[..at];
    let Some(set) = head.rfind("[ValidateSet(") else { return Vec::new() };
    let list = &head[set + "[ValidateSet(".len()..];
    let Some(end) = list.find(")]") else { return Vec::new() };
    list[..end]
        .split(',')
        .map(|s| s.trim().trim_matches('\'').to_string())
        .filter(|s| !s.is_empty() && s != "none" && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'))
        .collect()
}

#[tauri::command]
fn experiments(tag: String) -> Vec<String> {
    if !valid_tag(&tag) {
        return Vec::new();
    }
    versions_dir()
        .ok()
        .and_then(|d| std::fs::read_to_string(d.join(&tag).join("scripts").join("PLAY_AMD.ps1")).ok())
        .map(|s| experiments_of(&s))
        .unwrap_or_default()
}

fn read_config() -> Config {
    let mut c: Config = config_file()
        .ok()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    if c.texture_room == 0 {
        c.texture_room = 80;
    }
    if c.texture_reserve_mb == 0 {
        c.texture_reserve_mb = 3072;
    }
    c
}

fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, bytes).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, path).map_err(|e| e.to_string())
}

fn read_settings() -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let Ok(text) = settings_file().and_then(|p| std::fs::read_to_string(p).map_err(|e| e.to_string())) else {
        return out;
    };
    for line in text.lines().take(200) {
        let Some((k, v)) = line.split_once('=') else { continue };
        let (k, v) = (k.trim(), v.trim());
        if let Some((_, allowed)) = MENU_ALLOWED.iter().find(|(key, _)| *key == k) {
            if allowed.contains(&v) {
                out.insert(k.to_string(), v.to_string());
            }
        }
    }
    out
}

#[derive(Serialize)]
pub struct State {
    launcher_version: &'static str,
    config: Config,
    settings: BTreeMap<String, String>,
    installed: Vec<String>,
    game_ok: bool,
    tables_ok: bool,
    pwsh_ok: bool,
    discord: &'static str,
    github: &'static str,
}

/// A tag's numbers in order (`v0.2.0-beta.8.1` → 0, 2, 0, 8, 1); a release
/// without a pre-release part sorts after its betas.
fn version_key(tag: &str) -> (Vec<u64>, bool, Vec<u64>) {
    let numbers = |s: &str| -> Vec<u64> {
        s.split(|c: char| !c.is_ascii_digit()).filter(|p| !p.is_empty()).filter_map(|p| p.parse().ok()).collect()
    };
    let (core, pre) = tag.split_once('-').map_or((tag, None), |(c, p)| (c, Some(p)));
    (numbers(core), pre.is_none(), pre.map(numbers).unwrap_or_default())
}

fn installed_tags() -> Vec<String> {
    let mut tags: Vec<String> = versions_dir()
        .ok()
        .and_then(|d| std::fs::read_dir(d).ok())
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|t| valid_tag(t))
        .filter(|t| versions_dir().map(|d| d.join(t).join("victory-amd.exe").is_file()).unwrap_or(false))
        .collect();
    // By version, not as text: v0.2.0-beta.9 comes before v0.2.0-beta.11.
    tags.sort_by_key(|t| version_key(t));
    tags
}

fn game_ok(dir: &str) -> bool {
    !dir.is_empty() && Path::new(dir).join("game_scarlett_master.exe").is_file()
}

fn tables_path(c: &Config) -> Option<PathBuf> {
    if !c.tables_path.is_empty() && Path::new(&c.tables_path).is_file() {
        return Some(PathBuf::from(&c.tables_path));
    }
    default_tables().ok().filter(|p| p.is_file())
}

/// The size of a BCPack table file the runtime accepts (victory-formats `TABLES_SIZE`):
/// 128 x 9 u16 model frequencies, the rank tables, 512 u16 BC7 control words and
/// 255 dictionary entries per format.
const TABLES_SIZE: u64 = (128 * 9 * 2 + 256 + 64 + 256 + 64 + 64 + 512 * 2 + 255 * (6 + 16 + 8 + 32 + 2 + 16 + 4 + 32 + 25 + 33 + 50 + 66)) as u64;

/// Whether `bytes` look like the runtime's table file: the exact size, and every
/// frequency model tiles 65536 with no empty bucket (the runtime's own first check).
fn tables_bytes_valid(bytes: &[u8]) -> bool {
    if bytes.len() as u64 != TABLES_SIZE {
        return false;
    }
    (0..128).all(|m| {
        let used = m / 16 + 2;
        let mut at = 0u32;
        for b in 0..used {
            let at_byte = (m * 9 + b) * 2;
            let f = u32::from(u16::from_le_bytes([bytes[at_byte], bytes[at_byte + 1]]));
            if f == 0 {
                return false;
            }
            at += f << b.saturating_sub(1);
        }
        at == 1 << 16
    })
}

fn tables_file_valid(path: &Path) -> bool {
    std::fs::metadata(path).is_ok_and(|m| m.is_file() && m.len() == TABLES_SIZE)
        && std::fs::read(path).is_ok_and(|b| tables_bytes_valid(&b))
}

/// Looks for the player's own table file where people usually leave it: the game
/// folder, Downloads, Desktop and Documents (and their OneDrive copies), two
/// folders deep. Only `.bin` files of the exact size are read; nothing is
/// downloaded and nothing leaves the PC.
fn find_own_tables(c: &Config) -> Option<PathBuf> {
    let mut roots: Vec<PathBuf> = Vec::new();
    if !c.game_dir.is_empty() {
        roots.push(PathBuf::from(&c.game_dir));
    }
    if let Some(home) = std::env::var_os("USERPROFILE").map(PathBuf::from) {
        for d in ["Downloads", "Desktop", "Documents", "OneDrive/Desktop", "OneDrive/Documents", "OneDrive/Escritorio", "OneDrive/Documentos", "Escritorio", "Documentos", "Descargas"] {
            roots.push(home.join(d));
        }
    }
    let mut budget = 20_000usize;
    fn walk(dir: &Path, depth: u32, budget: &mut usize) -> Option<PathBuf> {
        let entries = std::fs::read_dir(dir).ok()?;
        let mut dirs = Vec::new();
        for e in entries.flatten() {
            if *budget == 0 {
                return None;
            }
            *budget -= 1;
            let path = e.path();
            let Ok(kind) = e.file_type() else { continue };
            if kind.is_dir() && !kind.is_symlink() {
                dirs.push(path);
            } else if kind.is_file()
                && path.extension().is_some_and(|x| x.eq_ignore_ascii_case("bin"))
                && e.metadata().is_ok_and(|m| m.len() == TABLES_SIZE)
                && tables_file_valid(&path)
            {
                return Some(path);
            }
        }
        if depth == 0 {
            return None;
        }
        dirs.into_iter().find_map(|d| walk(&d, depth - 1, budget))
    }
    roots.iter().filter(|r| r.is_dir()).find_map(|r| walk(r, 2, &mut budget))
}

#[derive(Serialize)]
pub struct TablesFound {
    /// "ok" (already in place), "copied" (found and put in place), "invalid" (the
    /// chosen file is not a table file), "missing" (none found).
    status: &'static str,
    path: String,
    state: State,
}

/// Puts the player's own tables in the launcher's place if they are anywhere usual.
#[tauri::command]
fn detect_tables() -> Result<TablesFound, String> {
    let mut c = read_config();
    if let Some(p) = tables_path(&c) {
        if tables_file_valid(&p) {
            return Ok(TablesFound { status: "ok", path: p.display().to_string(), state: get_state() });
        }
        if !c.tables_path.is_empty() {
            return Ok(TablesFound { status: "invalid", path: p.display().to_string(), state: get_state() });
        }
    }
    let Some(found) = find_own_tables(&c) else {
        return Ok(TablesFound { status: "missing", path: String::new(), state: get_state() });
    };
    let target = default_tables()?;
    if let Some(dir) = target.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    std::fs::copy(&found, &target).map_err(|e| e.to_string())?;
    if !tables_file_valid(&target) {
        return Err("the copied table file does not read back".into());
    }
    c.tables_path = target.display().to_string();
    write_atomic(&config_file()?, serde_json::to_string_pretty(&c).map_err(|e| e.to_string())?.as_bytes())?;
    Ok(TablesFound { status: "copied", path: found.display().to_string(), state: get_state() })
}

/// The installed PowerShell 7, by absolute path from PATH (never the current folder).
fn pwsh() -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .filter(|d| d.is_absolute())
        .map(|d| d.join("pwsh.exe"))
        .find(|p| p.is_file())
}

#[tauri::command]
fn get_state() -> State {
    let config = read_config();
    State {
        launcher_version: LAUNCHER_VERSION,
        game_ok: game_ok(&config.game_dir),
        tables_ok: tables_path(&config).is_some_and(|p| tables_file_valid(&p)),
        pwsh_ok: pwsh().is_some(),
        settings: read_settings(),
        installed: installed_tags(),
        config,
        discord: DISCORD,
        github: GITHUB,
    }
}

#[tauri::command]
fn save_config(config: Config) -> Result<State, String> {
    let mut c = config;
    if !c.selected.is_empty() && !valid_tag(&c.selected) {
        return Err("invalid version".into());
    }
    if c.experiment.len() > 40 || !c.experiment.chars().all(|ch| ch.is_ascii_alphanumeric() || ch == '-') {
        return Err("invalid test mode".into());
    }
    c.texture_room = c.texture_room.clamp(50, 97);
    c.texture_reserve_mb = c.texture_reserve_mb.min(8192);
    // The launcher's own count, never the page's copy.
    c.rt_prepared = read_config().rt_prepared;
    write_atomic(&config_file()?, serde_json::to_string_pretty(&c).map_err(|e| e.to_string())?.as_bytes())?;
    Ok(get_state())
}

#[tauri::command]
fn save_settings(settings: BTreeMap<String, String>) -> Result<State, String> {
    let mut text = String::from("# Saved by the F1 menu or the VIctory Bogdy launcher; applied at every start (an empty value: unset).\n");
    for (key, allowed) in MENU_ALLOWED {
        if let Some(v) = settings.get(*key) {
            if !allowed.contains(&v.as_str()) {
                return Err(format!("{key}: value not allowed"));
            }
            text.push_str(&format!("{key}={v}\n"));
        }
    }
    write_atomic(&settings_file()?, text.as_bytes())?;
    Ok(get_state())
}

#[derive(Deserialize)]
struct GhAsset {
    name: String,
    size: u64,
    digest: Option<String>,
    browser_download_url: String,
}
#[derive(Deserialize)]
struct GhRelease {
    tag_name: String,
    name: Option<String>,
    prerelease: bool,
    draft: bool,
    published_at: Option<String>,
    body: Option<String>,
    html_url: String,
    assets: Vec<GhAsset>,
}

#[derive(Serialize, Clone)]
pub struct ReleaseInfo {
    tag: String,
    name: String,
    prerelease: bool,
    published: String,
    notes: String,
    url: String,
    zip_size: u64,
    installable: bool,
    installed: bool,
}

fn client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .user_agent(USER_AGENT)
        .https_only(true)
        .timeout(std::time::Duration::from_secs(600))
        .build()
        .map_err(|e| e.to_string())
}

async fn fetch_releases() -> Result<Vec<GhRelease>, String> {
    let url = format!("https://api.github.com/repos/{REPO}/releases?per_page=50");
    let r = client()?
        .get(url)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if !r.status().is_success() {
        return Err(format!("GitHub answered {}", r.status()));
    }
    r.json().await.map_err(|e| e.to_string())
}

fn zip_asset<'a>(r: &'a GhRelease) -> Option<&'a GhAsset> {
    r.assets.iter().find(|a| {
        a.name.starts_with(&format!("victory-bogdy-{}-windows-x64-", r.tag_name))
            && a.name.ends_with(".zip")
            && a.digest.as_deref().is_some_and(|d| d.starts_with("sha256:") && d.len() == 71)
    })
}

#[tauri::command]
async fn list_releases() -> Result<Vec<ReleaseInfo>, String> {
    let installed = installed_tags();
    let mut found: Vec<GhRelease> = fetch_releases().await?;
    // Newest version first, by number: GitHub's own order is not by version
    // (beta.9 came before beta.11).
    found.sort_by_key(|r| std::cmp::Reverse(version_key(&r.tag_name)));
    Ok(found
        .into_iter()
        .filter(|r| !r.draft && valid_tag(&r.tag_name))
        .map(|r| {
            let zip = zip_asset(&r);
            ReleaseInfo {
                installed: installed.contains(&r.tag_name),
                installable: zip.is_some(),
                zip_size: zip.map_or(0, |a| a.size),
                name: r.name.clone().unwrap_or_else(|| r.tag_name.clone()),
                published: r.published_at.clone().unwrap_or_default(),
                notes: r.body.clone().unwrap_or_default().chars().take(6000).collect(),
                url: r.html_url.clone(),
                prerelease: r.prerelease,
                tag: r.tag_name,
            }
        })
        .collect())
}

#[derive(Serialize, Clone)]
struct Progress {
    tag: String,
    stage: &'static str,
    done: u64,
    total: u64,
}

fn sha256_file(path: &Path) -> Result<String, String> {
    let mut f = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = f.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(hex::encode(h.finalize()))
}

#[tauri::command]
async fn install_release(app: AppHandle, tag: String) -> Result<State, String> {
    use futures_util::StreamExt;
    use tokio::io::AsyncWriteExt;
    if !valid_tag(&tag) {
        return Err("invalid version".into());
    }
    let releases = fetch_releases().await?;
    let release = releases.iter().find(|r| r.tag_name == tag).ok_or("release not found")?;
    let asset = zip_asset(release).ok_or("this release has no verifiable ZIP")?;
    if !asset.browser_download_url.starts_with("https://github.com/") {
        return Err("unexpected download address".into());
    }
    let expected = asset.digest.as_deref().unwrap_or_default().trim_start_matches("sha256:").to_ascii_lowercase();
    let root = versions_dir()?;
    tokio::fs::create_dir_all(&root).await.map_err(|e| e.to_string())?;
    let zip_path = root.join(format!("{tag}.zip.part"));
    let resp = client()?.get(&asset.browser_download_url).send().await.map_err(|e| e.to_string())?;
    if !resp.status().is_success() {
        return Err(format!("download answered {}", resp.status()));
    }
    let total = resp.content_length().unwrap_or(asset.size);
    let mut file = tokio::fs::File::create(&zip_path).await.map_err(|e| e.to_string())?;
    let mut hasher = Sha256::new();
    let mut done = 0u64;
    let mut stream = resp.bytes_stream();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|e| e.to_string())?;
        hasher.update(&chunk);
        file.write_all(&chunk).await.map_err(|e| e.to_string())?;
        done += chunk.len() as u64;
        let _ = app.emit("install-progress", Progress { tag: tag.clone(), stage: "download", done, total });
    }
    file.flush().await.map_err(|e| e.to_string())?;
    drop(file);
    if hex::encode(hasher.finalize()) != expected {
        let _ = std::fs::remove_file(&zip_path);
        return Err("the download does not match GitHub's SHA-256: nothing was installed".into());
    }
    let _ = app.emit("install-progress", Progress { tag: tag.clone(), stage: "extract", done: 0, total: 1 });
    let staging = root.join(format!("{tag}.staging"));
    let final_dir = root.join(&tag);
    let zp = zip_path.clone();
    let st = staging.clone();
    tauri::async_runtime::spawn_blocking(move || extract(&zp, &st))
        .await
        .map_err(|e| e.to_string())??;
    let _ = std::fs::remove_file(&zip_path);
    // The executable must be the one its build manifest names.
    let manifest: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(staging.join("build-info.json")).map_err(|_| "the release has no build manifest")?,
    )
    .map_err(|e| e.to_string())?;
    let want = manifest.get("sha256").and_then(|v| v.as_str()).unwrap_or_default().to_ascii_lowercase();
    let got = sha256_file(&staging.join("victory-amd.exe"))?;
    if want.len() != 64 || got != want {
        let _ = std::fs::remove_dir_all(&staging);
        return Err("the executable does not match its build manifest: nothing was installed".into());
    }
    if final_dir.exists() {
        std::fs::remove_dir_all(&final_dir).map_err(|e| e.to_string())?;
    }
    std::fs::rename(&staging, &final_dir).map_err(|e| e.to_string())?;
    let _ = app.emit("install-progress", Progress { tag: tag.clone(), stage: "done", done: 1, total: 1 });
    Ok(get_state())
}

/// Extracts every entry under `to`; a name that would leave the folder is refused.
fn extract(zip_path: &Path, to: &Path) -> Result<(), String> {
    if to.exists() {
        std::fs::remove_dir_all(to).map_err(|e| e.to_string())?;
    }
    std::fs::create_dir_all(to).map_err(|e| e.to_string())?;
    let f = std::fs::File::open(zip_path).map_err(|e| e.to_string())?;
    let mut archive = zip::ZipArchive::new(f).map_err(|e| e.to_string())?;
    if archive.len() > 512 {
        return Err("unexpected archive".into());
    }
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).map_err(|e| e.to_string())?;
        let Some(rel) = entry.enclosed_name() else {
            return Err("unsafe path in the archive".into());
        };
        let out = to.join(rel);
        if entry.is_dir() {
            std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
            continue;
        }
        if let Some(p) = out.parent() {
            std::fs::create_dir_all(p).map_err(|e| e.to_string())?;
        }
        let mut w = std::fs::File::create(&out).map_err(|e| e.to_string())?;
        std::io::copy(&mut entry, &mut w).map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[tauri::command]
fn uninstall_release(tag: String) -> Result<State, String> {
    if !valid_tag(&tag) {
        return Err("invalid version".into());
    }
    let dir = versions_dir()?.join(&tag);
    if dir.is_dir() {
        std::fs::remove_dir_all(dir).map_err(|e| e.to_string())?;
    }
    Ok(get_state())
}

/// Starts the version; `true` when it is a ray tracing start that prepares first.
#[tauri::command]
fn play(tag: String) -> Result<bool, String> {
    use std::os::windows::process::CommandExt;
    if !valid_tag(&tag) {
        return Err("invalid version".into());
    }
    let config = read_config();
    if !game_ok(&config.game_dir) {
        return Err("choose the folder that holds game_scarlett_master.exe first".into());
    }
    let dir = versions_dir()?.join(&tag);
    let exe = dir.join("victory-amd.exe");
    let script = dir.join("scripts").join("PLAY_AMD.ps1");
    if !exe.is_file() || !script.is_file() {
        return Err("this version is not installed".into());
    }
    let shell = pwsh().ok_or("PowerShell 7 is required")?;
    let script_text = std::fs::read_to_string(&script).unwrap_or_default();
    // Ray tracing preparations counted when they complete (the script's marker), not when started.
    let marker_counts = script_text.contains("prepared-sets.txt");
    let mut config = config;
    if marker_counts {
        let done = completed_preparations(&dir.join("prepared-sets.txt"), RT_SET);
        config.rt_prepared.insert(tag.clone(), done);
    }
    let picture = read_settings().get("VICTORY_MENU_PICTURE").cloned().unwrap_or_else(|| "1080p-to-1440p".into());
    let mut args: Vec<String> = vec![
        "-NoProfile".into(),
        "-ExecutionPolicy".into(),
        "RemoteSigned".into(),
        "-File".into(),
        script.display().to_string(),
        "-Executable".into(),
        exe.display().to_string(),
        "-GameDirectory".into(),
        config.game_dir.clone(),
        "-PerformanceProfile".into(),
        "portable".into(),
        "-TextureRoomPercent".into(),
        config.texture_room.clamp(50, 97).to_string(),
        "-TextureTargetReserveMB".into(),
        config.texture_reserve_mb.min(8192).to_string(),
        "-NoConsole".into(),
    ];
    args.extend(picture_args(&picture, &script_text));
    let (mode, rt_prepare) = mode_args(&config, &tag, &script_text);
    args.extend(mode);
    let mut cmd = std::process::Command::new(shell);
    cmd.args(&args).current_dir(&dir).env("NoDefaultCurrentDirectoryInExePath", "1");
    if let Some(t) = tables_path(&config) {
        cmd.env("VICTORY_BCPACK_TABLES", t);
    }
    // A console of its own, as the release's .cmd launchers have: what the start says stays readable.
    const CREATE_NEW_CONSOLE: u32 = 0x0000_0010;
    cmd.creation_flags(CREATE_NEW_CONSOLE).spawn().map_err(|e| e.to_string())?;
    if rt_prepare && !marker_counts {
        let mut c = read_config();
        *c.rt_prepared.entry(tag).or_insert(0) += 1;
        write_atomic(&config_file()?, serde_json::to_string_pretty(&c).map_err(|e| e.to_string())?.as_bytes())?;
    }
    Ok(rt_prepare)
}

/// How many preparations with `set` a version's script noted as completed.
fn completed_preparations(marker: &std::path::Path, set: &str) -> u32 {
    std::fs::read_to_string(marker)
        .map(|t| t.lines().filter(|l| l.trim().trim_start_matches('\u{feff}') == set).count() as u32)
        .unwrap_or(0)
}

#[tauri::command]
fn open_link(app: AppHandle, which: String) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    let url = match which.as_str() {
        "discord" => DISCORD.to_string(),
        "github" => GITHUB.to_string(),
        "releases" => format!("{GITHUB}/releases"),
        _ => return Err("unknown link".into()),
    };
    app.opener().open_url(url, None::<&str>).map_err(|e| e.to_string())
}

#[tauri::command]
fn open_folder(app: AppHandle, which: String) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    let path = match which.as_str() {
        "versions" => versions_dir()?,
        "logs" => local_app_data()?.join("VIctoryBogdy").join("amd-preload-v1").join("logs"),
        "game" => PathBuf::from(read_config().game_dir),
        _ => return Err("unknown folder".into()),
    };
    std::fs::create_dir_all(&path).ok();
    app.opener().open_path(path.display().to_string(), None::<&str>).map_err(|e| e.to_string())
}

#[derive(Deserialize)]
struct GhContent {
    name: String,
    download_url: Option<String>,
}

/// The newest notice the project posted to Discord (docs/updates/NNNN.<lang>.md).
#[tauri::command]
async fn latest_news(lang: String) -> Result<String, String> {
    let lang = if lang == "en" { "en" } else { "es" };
    let mut best = String::new();
    for branch in ["experiment/amd-preload", "main"] {
        let url = format!("https://api.github.com/repos/{REPO}/contents/docs/updates?ref={branch}");
        let Ok(r) = client()?.get(url).header("Accept", "application/vnd.github+json").send().await else { continue };
        let Ok(list) = r.json::<Vec<GhContent>>().await else { continue };
        let suffix = format!(".{lang}.md");
        if let Some(item) = list
            .iter()
            .filter(|c| c.name.len() == 4 + suffix.len() && c.name.ends_with(&suffix) && c.name[..4].chars().all(|ch| ch.is_ascii_digit()))
            .max_by(|a, b| a.name.cmp(&b.name))
        {
            if item.name > best {
                best = item.name.clone();
                if let Some(u) = &item.download_url {
                    if u.starts_with("https://raw.githubusercontent.com/") {
                        if let Ok(t) = client()?.get(u).send().await {
                            if let Ok(text) = t.text().await {
                                best = format!("{}\n{}", item.name, text.chars().take(4000).collect::<String>());
                            }
                        }
                    }
                }
            }
        }
    }
    if best.is_empty() {
        Err("no news".into())
    } else {
        Ok(best.split_once('\n').map(|(_, t)| t.to_string()).unwrap_or(best))
    }
}

/// A newer launcher on the releases page (tags `launcher-vX.Y.Z`), if any.
#[tauri::command]
async fn launcher_update() -> Result<Option<String>, String> {
    let url = format!("https://api.github.com/repos/{REPO}/releases?per_page=50");
    let list: Vec<serde_json::Value> = client()?
        .get(url)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(|e| e.to_string())?
        .json()
        .await
        .map_err(|e| e.to_string())?;
    let parse = |v: &str| -> Option<(u32, u32, u32)> {
        let mut it = v.split('.').map(|p| p.parse::<u32>().ok());
        Some((it.next()??, it.next()??, it.next()??))
    };
    let mine = parse(LAUNCHER_VERSION);
    let newest = list
        .iter()
        .filter_map(|r| r.get("tag_name")?.as_str()?.strip_prefix("launcher-v").map(str::to_string))
        .filter_map(|v| parse(&v).map(|p| (p, v)))
        .max_by_key(|(p, _)| *p);
    Ok(newest.filter(|(p, _)| Some(*p) > mine).map(|(_, v)| v))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            get_state,
            save_config,
            save_settings,
            list_releases,
            install_release,
            uninstall_release,
            play,
            open_link,
            open_folder,
            experiments,
            latest_news,
            launcher_update,
            detect_tables
        ])
        .run(tauri::generate_context!())
        .expect("error while running the launcher");
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A table file of the right shape: each used bucket shares 65536 evenly
    /// enough to tile it (synthetic numbers, not the format's tables).
    fn synthetic_tables() -> Vec<u8> {
        let mut t = vec![0u8; TABLES_SIZE as usize];
        for m in 0..128 {
            let used = m / 16 + 2;
            // Buckets b > 0 count 2^(b-1) symbols; give bucket 0 the rest.
            let mut freqs = vec![0u32; used];
            let mut rest = 1u32 << 16;
            for b in (1..used).rev() {
                freqs[b] = 1;
                rest -= 1 << (b - 1);
            }
            freqs[0] = rest;
            if freqs[0] > u32::from(u16::MAX) {
                // Move weight into bucket 1 (one symbol) until bucket 0 fits a u16.
                let over = freqs[0] - u32::from(u16::MAX);
                freqs[0] -= over;
                freqs[1] += over;
            }
            for (b, f) in freqs.iter().enumerate() {
                let at = (m * 9 + b) * 2;
                t[at..at + 2].copy_from_slice(&(*f as u16).to_le_bytes());
            }
        }
        t
    }

    #[test]
    fn table_files_are_recognised_by_size_and_models() {
        let good = synthetic_tables();
        assert!(tables_bytes_valid(&good));
        assert!(!tables_bytes_valid(&good[..good.len() - 1]));
        let mut empty_bucket = good.clone();
        empty_bucket[0] = 0;
        empty_bucket[1] = 0;
        assert!(!tables_bytes_valid(&empty_bucket));
        assert!(!tables_bytes_valid(&vec![0u8; TABLES_SIZE as usize]));
    }

    #[test]
    fn the_table_size_is_the_runtimes() {
        assert_eq!(TABLES_SIZE, 77_982);
    }


    #[test]
    fn tags_are_checked() {
        assert!(valid_tag("v0.2.0-beta.9"));
        assert!(valid_tag("v0.2.0-beta.8.1"));
        assert!(valid_tag("v1.0.0"));
        assert!(!valid_tag("v0.2.0-beta.9/../x"));
        assert!(!valid_tag("launcher-v0.1.0"));
        assert!(!valid_tag("v0.2"));
        assert!(!valid_tag("v0.2.0-"));
    }

    #[test]
    fn versions_sort_by_number() {
        let mut tags = vec!["v0.2.0-beta.9", "v0.2.0-beta.11", "v0.2.0-beta.8.1", "v0.2.0-beta.10", "v0.2.0"];
        tags.sort_by_key(|t| version_key(t));
        assert_eq!(tags, ["v0.2.0-beta.8.1", "v0.2.0-beta.9", "v0.2.0-beta.10", "v0.2.0-beta.11", "v0.2.0"]);
    }

    #[test]
    fn experiments_come_from_the_script_set() {
        let script = include_str!("../../../scripts/PLAY_AMD.ps1");
        let sets = experiments_of(script);
        assert!(sets.contains(&"fewer-threads".to_string()), "{sets:?}");
        assert!(!sets.contains(&"none".to_string()));
        assert!(experiments_of("param([string]$GameDirectory)").is_empty());
    }

    #[test]
    fn pictures_map_to_the_script_arguments() {
        let script = include_str!("../../../scripts/PLAY_AMD.ps1");
        assert_eq!(
            picture_args("1080p-fsr", script),
            ["-Console", "series-x", "-Picture", "1080p-fsr", "-FsrFrameGeneration", "-FrameGenerationStartOff", "-FsrFallback"]
        );
        // A script without the picture: the Series X default, never an argument it would refuse.
        let old = "[ValidateSet('default','1080p-to-1440p','native-1440p')][string]$Picture='default'";
        assert_eq!(picture_args("1080p-fsr", old), ["-Console", "series-x"]);
        assert_eq!(picture_args("1080p-to-1440p", script), ["-Console", "series-x", "-Picture", "1080p-to-1440p"]);
        assert_eq!(picture_args("series-s-fsr", script), ["-Console", "series-s", "-FsrFrameGeneration", "-FrameGenerationStartOff", "-FsrFallback"]);
        // An older script without the fallback switch never gets it.
        let older = "[ValidateSet('default','1080p-to-1440p','native-1440p','1080p-fsr')][string]$Picture='default'";
        assert!(!picture_args("series-s-fsr", older).iter().any(|a| a == "-FsrFallback"));
        let fallback = script;
        assert_eq!(picture_args("series-s-fsr", fallback).last().map(String::as_str), Some("-FsrFallback"));
        assert!(!picture_args("series-x", fallback).iter().any(|a| a == "-FsrFallback"));
        assert_eq!(picture_args("series-s", script), ["-Console", "series-s"]);
    }

    #[test]
    fn ray_tracing_wins_and_prepares_its_first_starts() {
        let script = include_str!("../../../scripts/PLAY_AMD.ps1");
        assert!(experiments_of(script).contains(&RT_SET.to_string()));
        let tag = "v0.2.0-beta.12";
        let mut c = Config { skip_preparation: true, experiment: "cap-20".into(), ..Default::default() };
        // Off: the test mode and the saved preparation choice, as before.
        assert_eq!(mode_args(&c, tag, script), (vec!["-SkipPreparation".to_string(), "-Experiment".into(), "cap-20".into()], false));
        // On: rt-lite over the test mode, prepared on its first two starts of a version.
        c.ray_tracing = true;
        assert_eq!(mode_args(&c, tag, script), (vec!["-Experiment".to_string(), RT_SET.into()], true));
        c.rt_prepared.insert(tag.into(), 1);
        assert!(mode_args(&c, tag, script).1);
        c.rt_prepared.insert(tag.into(), RT_PREPARED_STARTS);
        assert_eq!(mode_args(&c, tag, script), (vec!["-SkipPreparation".to_string(), "-Experiment".into(), RT_SET.into()], false));
        // Another version prepares again.
        assert!(mode_args(&c, "v0.2.0-beta.13", script).1);
        // Without "skip preparation" every start prepares anyway.
        c.skip_preparation = false;
        assert_eq!(mode_args(&c, tag, script).0, ["-Experiment", RT_SET]);
        // A version without the set: no ray tracing, the test mode instead.
        let old = "[ValidateSet('none','cap-20')][string]$Experiment='none'";
        assert_eq!(mode_args(&c, "v0.2.0-beta.11", old), (vec!["-Experiment".to_string(), "cap-20".into()], false));
    }

    #[test]
    fn menu_values_match_the_launcher_script() {
        let script = include_str!("../../../scripts/PLAY_AMD.ps1");
        for (key, values) in MENU_ALLOWED {
            assert!(script.contains(key), "{key} missing from PLAY_AMD.ps1");
            for v in values.iter().filter(|v| !v.is_empty()) {
                assert!(script.contains(&format!("'{v}'")), "{key}={v} not accepted by PLAY_AMD.ps1");
            }
        }
    }

    /// Only preparations the script noted as completed count (a start closed while preparing does not).
    #[test]
    fn rt_preparations_count_when_completed() {
        let dir = std::env::temp_dir().join(format!("victory-launcher-marker-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let marker = dir.join("prepared-sets.txt");
        assert_eq!(completed_preparations(&marker, RT_SET), 0);
        std::fs::write(&marker, "\u{feff}rt-lite\r\nrt\r\nrt-lite\r\n").unwrap();
        assert_eq!(completed_preparations(&marker, RT_SET), 2);
        assert_eq!(completed_preparations(&marker, "rt"), 1);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
