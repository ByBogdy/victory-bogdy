// SPDX-License-Identifier: GPL-3.0-or-later
//! The optional story-mode mod menu: one of **Off** (default), **Kerosene** (the original, MIT,
//! github.com/ACDevkit/Kerosene) or **Bogdy Menu** (our fork of it, MIT, github.com/ByBogdy/bogdy-menu).
//! Both are ViceHook plugins with the same keys, so only one is ever in the game.
//!
//! Never bundled: the launcher fetches the menu's latest official release zip from GitHub, checks its
//! SHA-256 against the digest GitHub publishes for that asset (only URLs of that repo's releases, at most
//! [`MAX_ZIP`]), and unpacks the zip's `mods\` folder (and its `licenses\`) into
//! `%LOCALAPPDATA%\VIctoryBogdy\mods\menu-<id>`. The engine reads `.asi`/`.dll` from `<program>\mods`, so each
//! start copies the chosen menu into the version's own `mods` folder and takes the other one out (its
//! libraries, and its data folder back into the launcher's copy so the player's settings and bookmarks stay).
//! A marker file per menu says what a start copied: a player's own mods are never touched.
//!
//! For a local test of Bogdy Menu before it has a release, `VICTORY_BOGDY_MENU_ZIP` may name a zip on this
//! PC; its `<zip>.sha256` file (first word: the SHA-256) must match, as a published digest would.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub const MAX_ZIP: u64 = 64 << 20;
const RECORD: &str = "menus.json";
/// The record of launcher 0.4.x, when Kerosene was the only menu (files right in the store).
const OLD_RECORD: &str = "kerosene.json";
pub const OFF: &str = "off";
pub const LOCAL_ZIP_ENV: &str = "VICTORY_BOGDY_MENU_ZIP";

/// Where a menu comes from and what it puts in `mods`.
#[derive(Debug)]
pub struct Source {
    pub id: &'static str,
    pub name: &'static str,
    repo: &'static str,
    asset_prefix: &'static str,
    asset_suffix: &'static str,
    /// Its data folder beside the libraries (settings, lists, themes).
    data: &'static str,
    /// The libraries the engine loads.
    libraries: [&'static str; 2],
    /// What a start copied into a version's `mods` folder.
    copied: &'static str,
    /// The launcher writes `menu_key` into its settings (Kerosene: it doesn't know our engine's keys).
    menu_key: &'static str,
    set_menu_key: bool,
    pub licence: &'static str,
}

pub const KEROSENE: Source = Source {
    id: "kerosene",
    name: "Kerosene",
    repo: "ACDevkit/Kerosene",
    asset_prefix: "Kerosene-",
    asset_suffix: "-victory-darner.zip",
    data: "Kerosene",
    libraries: ["Kerosene.asi", "ViceHook.dll"],
    copied: ".victory-launcher-kerosene.txt",
    menu_key: "F2",
    set_menu_key: true,
    licence: "MIT",
};

pub const BOGDY: Source = Source {
    id: "bogdy",
    name: "Bogdy Menu",
    repo: "ByBogdy/bogdy-menu",
    asset_prefix: "BogdyMenu-",
    asset_suffix: "-victory.zip",
    data: "BogdyMenu",
    libraries: ["BogdyMenu.asi", "ViceHook.dll"],
    copied: ".victory-launcher-bogdy-menu.txt",
    // Bogdy Menu knows the VIctory-AMD engine itself (F2 menu, F6, F4, F11): its settings are left alone.
    menu_key: "F2",
    set_menu_key: false,
    licence: "MIT",
};

pub const SOURCES: [&Source; 2] = [&KEROSENE, &BOGDY];

pub fn source(id: &str) -> Option<&'static Source> {
    SOURCES.iter().copied().find(|s| s.id == id)
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Record {
    pub tag: String,
    pub asset: String,
    pub sha256: String,
}

/// `menus.json`: the choice (per player, for every version) and what is installed.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Menus {
    pub choice: String,
    #[serde(default)]
    pub installed: BTreeMap<String, Record>,
}

impl Default for Menus {
    fn default() -> Self {
        Menus { choice: OFF.into(), installed: BTreeMap::new() }
    }
}

#[derive(Serialize, Clone, Debug)]
pub struct MenuState {
    pub id: &'static str,
    pub name: &'static str,
    pub installed: bool,
    pub tag: String,
    pub sha256: String,
    pub menu_key: &'static str,
    pub licence: &'static str,
}

#[derive(Serialize, Clone, Debug)]
pub struct State {
    /// "off", "kerosene" or "bogdy".
    pub choice: String,
    pub menus: Vec<MenuState>,
    pub dir: String,
    /// A local test zip is set for Bogdy Menu (`VICTORY_BOGDY_MENU_ZIP`).
    pub local_test: bool,
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    browser_download_url: String,
    size: u64,
    digest: Option<String>,
}

pub fn store() -> Result<PathBuf, String> {
    Ok(crate::local_app_data()?.join("VIctoryBogdy").join("mods"))
}

/// `<store>\menu-<id>`: never the name of a data folder (`Kerosene`), which Windows would take for the same.
fn menu_dir(store: &Path, s: &Source) -> PathBuf {
    store.join(format!("menu-{}", s.id))
}

fn read_menus(store: &Path) -> Menus {
    std::fs::read_to_string(store.join(RECORD)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

fn write_menus(store: &Path, m: &Menus) -> Result<(), String> {
    std::fs::create_dir_all(store).map_err(|e| e.to_string())?;
    crate::write_atomic(&store.join(RECORD), serde_json::to_string_pretty(m).map_err(|e| e.to_string())?.as_bytes())
}

fn installed_in(dir: &Path, s: &Source) -> bool {
    s.libraries.iter().all(|f| dir.join(f).is_file())
}

/// Launcher 0.4.x kept Kerosene's files right in the store with `kerosene.json`: moved into
/// `<store>\menu-kerosene` once, its on/off becoming the choice.
fn migrate(store: &Path) -> Result<(), String> {
    #[derive(Deserialize)]
    struct Old {
        #[serde(default)]
        tag: String,
        #[serde(default)]
        asset: String,
        #[serde(default)]
        sha256: String,
        #[serde(default)]
        enabled: bool,
    }
    let old_path = store.join(OLD_RECORD);
    if !old_path.is_file() || store.join(RECORD).is_file() {
        return Ok(());
    }
    let old: Option<Old> = std::fs::read_to_string(&old_path).ok().and_then(|t| serde_json::from_str(&t).ok());
    let dir = menu_dir(store, &KEROSENE);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    for f in KEROSENE.libraries.iter().chain([KEROSENE.data].iter()) {
        let from = store.join(f);
        if from.exists() {
            std::fs::rename(&from, dir.join(f)).map_err(|e| format!("{}: {e}", from.display()))?;
        }
    }
    let mut m = Menus::default();
    if let Some(old) = old {
        if installed_in(&dir, &KEROSENE) {
            m.installed.insert(KEROSENE.id.into(), Record { tag: old.tag, asset: old.asset, sha256: old.sha256 });
            if old.enabled {
                m.choice = KEROSENE.id.into();
            }
        }
    }
    write_menus(store, &m)?;
    let _ = std::fs::remove_file(old_path);
    Ok(())
}

fn state_in(store: &Path) -> State {
    let m = read_menus(store);
    let menus = SOURCES
        .iter()
        .map(|s| {
            let r = m.installed.get(s.id).cloned().unwrap_or_default();
            let installed = installed_in(&menu_dir(store, s), s) && m.installed.contains_key(s.id);
            MenuState { id: s.id, name: s.name, installed, tag: r.tag, sha256: r.sha256, menu_key: s.menu_key, licence: s.licence }
        })
        .collect::<Vec<_>>();
    // A choice whose menu is gone counts as off.
    let choice = if menus.iter().any(|x| x.id == m.choice && x.installed) { m.choice } else { OFF.to_string() };
    State { choice, menus, dir: store.display().to_string(), local_test: local_zip().is_some() }
}

pub fn state() -> Result<State, String> {
    let store = store()?;
    migrate(&store)?;
    Ok(state_in(&store))
}

/// The release's zip for us, with the SHA-256 GitHub published for it (`sha256:<64 hex>`).
fn pick<'a>(s: &Source, r: &'a Release) -> Option<(&'a Asset, String)> {
    r.assets.iter().filter(|a| a.name.starts_with(s.asset_prefix) && a.name.ends_with(s.asset_suffix)).find_map(|a| {
        let hex = a.digest.as_deref()?.strip_prefix("sha256:")?.to_ascii_lowercase();
        (hex.len() == 64 && hex.chars().all(|c| c.is_ascii_hexdigit())).then_some((a, hex))
    })
}

fn allowed_url(s: &Source, url: &str) -> bool {
    url.starts_with(&format!("https://github.com/{}/releases/download/", s.repo))
}

/// `settings.ini` with `menu_key` set to `key`, the player's other lines kept.
fn with_menu_key(text: &str, key: &str) -> String {
    let mut out: Vec<String> = text
        .lines()
        .filter(|l| !l.trim_start().to_ascii_lowercase().starts_with("menu_key"))
        .map(str::to_string)
        .collect();
    out.push(format!("menu_key={key}"));
    out.join("\r\n") + "\r\n"
}

fn set_menu_key(dir: &Path, s: &Source) -> Result<(), String> {
    let ini = dir.join(s.data).join("settings.ini");
    let old = std::fs::read_to_string(&ini).unwrap_or_default();
    std::fs::create_dir_all(dir.join(s.data)).map_err(|e| e.to_string())?;
    std::fs::write(&ini, with_menu_key(&old, s.menu_key)).map_err(|e| e.to_string())
}

/// Unpacks the zip's `mods\` folder into `dir`, and its `licenses\` into `dir\licenses` (nothing else; no path
/// outside `dir`). The player's `settings.ini` stays over an update.
fn unpack(bytes: &[u8], dir: &Path, s: &Source) -> Result<usize, String> {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(|e| e.to_string())?;
    let mut files = 0;
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i).map_err(|e| e.to_string())?;
        let Some(path) = entry.enclosed_name() else { continue };
        let to = if let Ok(rest) = path.strip_prefix("mods") {
            if rest.as_os_str().is_empty() {
                continue;
            }
            if rest == Path::new(s.data).join("settings.ini") && dir.join(rest).is_file() {
                continue;
            }
            dir.join(rest)
        } else if let Ok(rest) = path.strip_prefix("licenses") {
            if rest.as_os_str().is_empty() {
                continue;
            }
            dir.join("licenses").join(rest)
        } else {
            continue;
        };
        if entry.is_dir() {
            std::fs::create_dir_all(&to).map_err(|e| e.to_string())?;
            continue;
        }
        if let Some(parent) = to.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let mut out = std::fs::File::create(&to).map_err(|e| e.to_string())?;
        std::io::copy(&mut entry, &mut out).map_err(|e| e.to_string())?;
        files += 1;
    }
    if !installed_in(dir, s) {
        return Err(format!("the {} zip lacks {}", s.name, s.libraries.join(" or ")));
    }
    Ok(files)
}

fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::Digest;
    hex::encode(sha2::Sha256::digest(bytes))
}

/// `VICTORY_BOGDY_MENU_ZIP`, when it names a zip on this PC.
fn local_zip() -> Option<PathBuf> {
    let p = PathBuf::from(std::env::var_os(LOCAL_ZIP_ENV)?);
    (p.extension().is_some_and(|e| e.eq_ignore_ascii_case("zip")) && p.is_file()).then_some(p)
}

/// A local test zip and the SHA-256 its `.sha256` file names; checked like a download.
fn read_local(zip: &Path) -> Result<(Vec<u8>, String), String> {
    let len = std::fs::metadata(zip).map_err(|e| e.to_string())?.len();
    if len > MAX_ZIP {
        return Err("the local Bogdy Menu zip is too big".into());
    }
    let mut side = zip.as_os_str().to_owned();
    side.push(".sha256");
    let want = std::fs::read_to_string(PathBuf::from(side)).map_err(|_| "the local zip has no .sha256 file beside it".to_string())?;
    let want = want.split_whitespace().next().unwrap_or_default().to_ascii_lowercase();
    if want.len() != 64 || !want.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err("the local zip's .sha256 file holds no SHA-256".into());
    }
    let bytes = std::fs::read(zip).map_err(|e| e.to_string())?;
    let got = sha256_hex(&bytes);
    if got != want {
        return Err(format!("SHA-256 mismatch: {got} instead of {want}"));
    }
    Ok((bytes, got))
}

/// Puts checked zip bytes in the menu's folder, records it and chooses it.
fn install_bytes(store: &Path, s: &Source, bytes: &[u8], rec: Record) -> Result<State, String> {
    let dir = menu_dir(store, s);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    unpack(bytes, &dir, s)?;
    if s.set_menu_key {
        set_menu_key(&dir, s)?;
    }
    let mut m = read_menus(store);
    m.installed.insert(s.id.into(), rec);
    m.choice = s.id.into();
    write_menus(store, &m)?;
    Ok(state_in(store))
}

/// Fetches, checks and installs a menu's latest official release; that menu is chosen afterwards.
pub async fn install(client: &reqwest::Client, id: &str) -> Result<State, String> {
    let s = source(id).ok_or("unknown menu")?;
    let store = store()?;
    migrate(&store)?;
    if s.id == BOGDY.id {
        if let Some(zip) = local_zip() {
            let (bytes, sha) = read_local(&zip)?;
            let asset = zip.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            return install_bytes(&store, s, &bytes, Record { tag: "local-test".into(), asset, sha256: sha });
        }
    }
    let url = format!("https://api.github.com/repos/{}/releases/latest", s.repo);
    let r = client.get(url).header("Accept", "application/vnd.github+json").send().await.map_err(|e| e.to_string())?;
    if r.status() == reqwest::StatusCode::NOT_FOUND {
        return Err(format!("{} has no release yet", s.name));
    }
    if !r.status().is_success() {
        return Err(format!("GitHub answered {}", r.status()));
    }
    let release: Release = r.json().await.map_err(|e| e.to_string())?;
    let (asset, want) = pick(s, &release).ok_or_else(|| format!("the latest {} release has no checked zip for VIctory", s.name))?;
    let (asset_name, tag) = (asset.name.clone(), release.tag_name.clone());
    if asset.size > MAX_ZIP || !allowed_url(s, &asset.browser_download_url) {
        return Err(format!("unexpected {} download", s.name));
    }
    let r = client.get(&asset.browser_download_url).send().await.map_err(|e| e.to_string())?;
    if !r.status().is_success() {
        return Err(format!("GitHub answered {}", r.status()));
    }
    let bytes = r.bytes().await.map_err(|e| e.to_string())?;
    if bytes.len() as u64 > MAX_ZIP {
        return Err(format!("unexpected {} download", s.name));
    }
    let got = sha256_hex(&bytes);
    if got != want {
        return Err(format!("SHA-256 mismatch: {got} instead of {want}"));
    }
    install_bytes(&store, s, &bytes, Record { tag, asset: asset_name, sha256: got })
}

/// "off" or an installed menu.
pub fn choose(choice: &str) -> Result<State, String> {
    let store = store()?;
    migrate(&store)?;
    choose_in(&store, choice)
}

fn choose_in(store: &Path, choice: &str) -> Result<State, String> {
    let mut m = read_menus(store);
    if choice != OFF {
        let s = source(choice).ok_or("unknown menu")?;
        if !(m.installed.contains_key(s.id) && installed_in(&menu_dir(store, s), s)) {
            return Err(format!("{} is not installed", s.name));
        }
    }
    m.choice = choice.into();
    write_menus(store, &m)?;
    Ok(state_in(store))
}

/// Removes a menu from the launcher's folder and from every version it was copied into.
pub fn uninstall(id: &str, version_dirs: &[PathBuf]) -> Result<State, String> {
    let s = source(id).ok_or("unknown menu")?;
    let store = store()?;
    migrate(&store)?;
    uninstall_in(&store, s, version_dirs)
}

fn uninstall_in(store: &Path, s: &Source, version_dirs: &[PathBuf]) -> Result<State, String> {
    for dir in version_dirs {
        remove_from(dir, s, None)?;
    }
    let dir = menu_dir(store, s);
    if dir.is_dir() {
        std::fs::remove_dir_all(&dir).map_err(|e| e.to_string())?;
    }
    let mut m = read_menus(store);
    m.installed.remove(s.id);
    if m.choice == s.id {
        m.choice = OFF.into();
    }
    write_menus(store, &m)?;
    Ok(state_in(store))
}

/// Takes a copied menu out of a version's `mods` folder: its libraries, its data folder (first copied back
/// into `keep`, the launcher's copy, when given) and its marker. Only what a start copied (the marker).
fn remove_from(version_dir: &Path, s: &Source, keep: Option<&Path>) -> Result<(), String> {
    let mods = version_dir.join("mods");
    if !mods.join(s.copied).is_file() {
        return Ok(());
    }
    for f in s.libraries {
        let p = mods.join(f);
        if p.is_file() {
            std::fs::remove_file(&p).map_err(|e| format!("{}: {e}", p.display()))?;
        }
    }
    let data = mods.join(s.data);
    if data.is_dir() {
        if let Some(keep) = keep.filter(|k| k.is_dir()) {
            copy_tree(&data, &keep.join(s.data), false).map_err(|e| e.to_string())?;
        }
        std::fs::remove_dir_all(&data).map_err(|e| e.to_string())?;
    }
    let _ = std::fs::remove_file(mods.join(s.copied));
    Ok(())
}

fn copy_tree(from: &Path, to: &Path, keep_settings: bool) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)?.flatten() {
        let (src, dst) = (e.path(), to.join(e.file_name()));
        if src.is_dir() {
            copy_tree(&src, &dst, keep_settings)?;
        } else if !(keep_settings && dst.is_file() && e.file_name().eq_ignore_ascii_case("settings.ini")) {
            std::fs::copy(&src, &dst)?;
        }
    }
    Ok(())
}

/// Before a start: the other menu out of `<version>\mods` (its data kept in the launcher's copy), then the
/// chosen one in. Off: both out.
pub fn sync_into(store: &Path, version_dir: &Path) -> Result<(), String> {
    migrate(store)?;
    let st = state_in(store);
    let chosen = source(&st.choice);
    for s in SOURCES {
        if chosen.is_none_or(|c| c.id != s.id) {
            remove_from(version_dir, s, Some(&menu_dir(store, s)))?;
        }
    }
    let Some(s) = chosen else { return Ok(()) };
    let dir = menu_dir(store, s);
    let mods = version_dir.join("mods");
    std::fs::create_dir_all(&mods).map_err(|e| e.to_string())?;
    for f in s.libraries {
        std::fs::copy(dir.join(f), mods.join(f)).map_err(|e| e.to_string())?;
    }
    if dir.join(s.data).is_dir() {
        copy_tree(&dir.join(s.data), &mods.join(s.data), true).map_err(|e| e.to_string())?;
    }
    std::fs::write(mods.join(s.copied), s.libraries.join("\r\n")).map_err(|e| e.to_string())
}

/// The folder with a menu's licence texts (from its zip), for "View licences".
pub fn licences_dir(id: &str) -> Result<PathBuf, String> {
    let s = source(id).ok_or("unknown menu")?;
    let dir = menu_dir(&store()?, s).join("licenses");
    if dir.is_dir() {
        Ok(dir)
    } else {
        Err(format!("{} is not installed", s.name))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("victory-launcher-menus-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn zip_of(files: &[(&str, &[u8])]) -> Vec<u8> {
        use std::io::Write;
        let mut w = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        for (name, data) in files {
            w.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
            w.write_all(data).unwrap();
        }
        w.finish().unwrap().into_inner()
    }

    fn rec() -> Record {
        Record { tag: "v1".into(), asset: "a.zip".into(), sha256: "00".repeat(32) }
    }

    fn put(store: &Path, s: &Source) {
        let dir = menu_dir(store, s);
        std::fs::create_dir_all(dir.join(s.data)).unwrap();
        for f in s.libraries {
            std::fs::write(dir.join(f), format!("{}:{f}", s.id)).unwrap();
        }
        std::fs::write(dir.join(s.data).join("settings.ini"), "x=1").unwrap();
        let mut m = read_menus(store);
        m.installed.insert(s.id.into(), rec());
        write_menus(store, &m).unwrap();
    }

    #[test]
    fn should_pick_only_each_menus_own_zip_with_a_published_sha256() {
        let a = |name: &str, digest: Option<&str>| Asset { name: name.into(), browser_download_url: String::new(), size: 1, digest: digest.map(String::from) };
        let good = format!("sha256:{}", "B7".repeat(32));
        let r = Release {
            tag_name: "v0.8.1-alpha".into(),
            assets: vec![a("Kerosene-0.8.1-alpha-larp.zip", Some(&good)), a("Kerosene-0.8.1-alpha-victory-darner.zip", Some(&good))],
        };
        let (asset, sha) = pick(&KEROSENE, &r).unwrap();
        assert_eq!(asset.name, "Kerosene-0.8.1-alpha-victory-darner.zip");
        assert_eq!(sha, "b7".repeat(32));
        assert!(pick(&BOGDY, &r).is_none(), "a Kerosene zip is never Bogdy Menu");
        let b = Release { tag_name: "v0.1.0".into(), assets: vec![a("BogdyMenu-0.1.0-victory.zip", Some(&good)), a("BogdyMenu-0.1.0-victory.zip.sha256", Some(&good))] };
        assert_eq!(pick(&BOGDY, &b).unwrap().0.name, "BogdyMenu-0.1.0-victory.zip");
        let none = Release { tag_name: "x".into(), assets: vec![a("BogdyMenu-1-victory.zip", None), a("BogdyMenu-1-victory.zip", Some("sha256:zz"))] };
        assert!(pick(&BOGDY, &none).is_none(), "no digest, no install");
    }

    #[test]
    fn should_allow_downloads_only_from_each_menus_own_releases() {
        assert!(allowed_url(&KEROSENE, "https://github.com/ACDevkit/Kerosene/releases/download/v1/Kerosene-1-victory-darner.zip"));
        assert!(allowed_url(&BOGDY, "https://github.com/ByBogdy/bogdy-menu/releases/download/v0.1.0/BogdyMenu-0.1.0-victory.zip"));
        assert!(!allowed_url(&BOGDY, "https://github.com/ACDevkit/Kerosene/releases/download/v1/x.zip"));
        assert!(!allowed_url(&BOGDY, "https://example.com/ByBogdy/bogdy-menu/releases/download/x.zip"));
        assert!(!allowed_url(&KEROSENE, "http://github.com/ACDevkit/Kerosene/releases/download/v1/x.zip"));
    }

    #[test]
    fn should_set_menu_key_f2_and_keep_the_other_lines() {
        assert_eq!(with_menu_key("", "F2"), "menu_key=F2\r\n");
        assert_eq!(with_menu_key("theme_file=a\nmenu_key = F7\nghost_key=F9", "F2"), "theme_file=a\r\nghost_key=F9\r\nmenu_key=F2\r\n");
    }

    #[test]
    fn should_unpack_only_mods_and_licenses_and_refuse_paths_outside() {
        let dir = scratch("unpack");
        let bytes = zip_of(&[
            ("INSTALL.txt", b"x"),
            ("mods/BogdyMenu.asi", b"asi"),
            ("mods/ViceHook.dll", b"dll"),
            ("mods/BogdyMenu/peds.txt", b"p"),
            ("licenses/ViceHook-LICENSE.txt", b"l"),
            ("mods/../../evil.txt", b"e"),
        ]);
        assert_eq!(unpack(&bytes, &dir, &BOGDY).unwrap(), 4);
        assert!(!dir.join("INSTALL.txt").exists());
        assert!(!dir.parent().unwrap().join("evil.txt").exists());
        assert_eq!(std::fs::read(dir.join("BogdyMenu").join("peds.txt")).unwrap(), b"p");
        assert_eq!(std::fs::read(dir.join("licenses").join("ViceHook-LICENSE.txt")).unwrap(), b"l");
        assert!(unpack(&zip_of(&[("mods/Kerosene.asi", b"a"), ("mods/ViceHook.dll", b"d")]), &scratch("wrong"), &BOGDY).is_err(), "a Kerosene zip");
        // An update keeps the player's settings.
        std::fs::write(dir.join("BogdyMenu").join("settings.ini"), "mine").unwrap();
        unpack(&zip_of(&[("mods/BogdyMenu.asi", b"a"), ("mods/ViceHook.dll", b"d"), ("mods/BogdyMenu/settings.ini", b"new")]), &dir, &BOGDY).unwrap();
        assert_eq!(std::fs::read_to_string(dir.join("BogdyMenu").join("settings.ini")).unwrap(), "mine");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn should_install_from_checked_bytes_and_choose_that_menu() {
        let store = scratch("install");
        let bytes = zip_of(&[("mods/Kerosene.asi", b"a"), ("mods/ViceHook.dll", b"d"), ("mods/Kerosene/peds.txt", b"p")]);
        let st = install_bytes(&store, &KEROSENE, &bytes, rec()).unwrap();
        assert_eq!(st.choice, "kerosene");
        assert!(st.menus.iter().find(|m| m.id == "kerosene").unwrap().installed);
        assert!(!st.menus.iter().find(|m| m.id == "bogdy").unwrap().installed);
        assert_eq!(std::fs::read_to_string(menu_dir(&store, &KEROSENE).join("Kerosene").join("settings.ini")).unwrap(), "menu_key=F2\r\n");
        assert!(choose_in(&store, "bogdy").is_err(), "not installed");
        assert_eq!(choose_in(&store, OFF).unwrap().choice, OFF);
        let _ = std::fs::remove_dir_all(store);
    }

    #[test]
    fn should_read_a_local_test_zip_only_with_a_matching_sha256_file() {
        let dir = scratch("local");
        let zip = dir.join("BogdyMenu-0.1.0-victory.zip");
        let bytes = zip_of(&[("mods/BogdyMenu.asi", b"a"), ("mods/ViceHook.dll", b"d")]);
        std::fs::write(&zip, &bytes).unwrap();
        assert!(read_local(&zip).is_err(), "no .sha256 beside it");
        std::fs::write(dir.join("BogdyMenu-0.1.0-victory.zip.sha256"), format!("{}  BogdyMenu-0.1.0-victory.zip", "ab".repeat(32))).unwrap();
        assert!(read_local(&zip).unwrap_err().contains("mismatch"));
        std::fs::write(dir.join("BogdyMenu-0.1.0-victory.zip.sha256"), sha256_hex(&bytes).to_uppercase()).unwrap();
        let (got, sha) = read_local(&zip).unwrap();
        assert_eq!((got, sha), (bytes.clone(), sha256_hex(&bytes)));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn should_copy_only_the_chosen_menu_and_take_the_other_out_keeping_its_settings() {
        let (store, version) = (scratch("store"), scratch("version"));
        put(&store, &KEROSENE);
        put(&store, &BOGDY);
        let mods = version.join("mods");
        std::fs::create_dir_all(&mods).unwrap();
        std::fs::write(mods.join("Other.asi"), "o").unwrap();
        // Off by default: nothing copied, the player's own mods never touched.
        sync_into(&store, &version).unwrap();
        assert!(!mods.join("Kerosene.asi").exists() && !mods.join("BogdyMenu.asi").exists());
        choose_in(&store, "kerosene").unwrap();
        sync_into(&store, &version).unwrap();
        assert!(mods.join("Kerosene.asi").is_file() && mods.join("Kerosene").join("settings.ini").is_file());
        assert_eq!(std::fs::read_to_string(mods.join("ViceHook.dll")).unwrap(), "kerosene:ViceHook.dll");
        // The player's settings in the version (written in game) stay over the next start.
        std::fs::write(mods.join("Kerosene").join("settings.ini"), "played").unwrap();
        sync_into(&store, &version).unwrap();
        assert_eq!(std::fs::read_to_string(mods.join("Kerosene").join("settings.ini")).unwrap(), "played");
        // Switch to Bogdy Menu: Kerosene's files leave the version, its settings go back to the launcher's copy.
        choose_in(&store, "bogdy").unwrap();
        sync_into(&store, &version).unwrap();
        assert!(!mods.join("Kerosene.asi").exists() && !mods.join("Kerosene").exists() && !mods.join(KEROSENE.copied).exists());
        assert_eq!(std::fs::read_to_string(menu_dir(&store, &KEROSENE).join("Kerosene").join("settings.ini")).unwrap(), "played");
        assert!(mods.join("BogdyMenu.asi").is_file() && mods.join(BOGDY.copied).is_file());
        assert_eq!(std::fs::read_to_string(mods.join("ViceHook.dll")).unwrap(), "bogdy:ViceHook.dll");
        // Off: both out, the player's own mod still there.
        choose_in(&store, OFF).unwrap();
        sync_into(&store, &version).unwrap();
        for f in ["Kerosene.asi", "BogdyMenu.asi", "ViceHook.dll"] {
            assert!(!mods.join(f).exists(), "{f}");
        }
        assert!(mods.join("Other.asi").is_file());
        let _ = std::fs::remove_dir_all(store);
        let _ = std::fs::remove_dir_all(version);
    }

    #[test]
    fn should_move_a_launcher_040_kerosene_install_into_its_folder_and_keep_it_on() {
        let store = scratch("migrate");
        for f in KEROSENE.libraries {
            std::fs::write(store.join(f), f).unwrap();
        }
        std::fs::create_dir_all(store.join("Kerosene")).unwrap();
        std::fs::write(store.join("Kerosene").join("settings.ini"), "menu_key=F2").unwrap();
        std::fs::write(store.join(OLD_RECORD), r#"{"tag":"v0.8.1-alpha","asset":"k.zip","sha256":"ab","enabled":true}"#).unwrap();
        migrate(&store).unwrap();
        assert!(!store.join(OLD_RECORD).exists() && !store.join("Kerosene.asi").exists());
        let st = state_in(&store);
        assert_eq!(st.choice, "kerosene");
        let k = st.menus.iter().find(|m| m.id == "kerosene").unwrap();
        assert!(k.installed && k.tag == "v0.8.1-alpha");
        assert!(menu_dir(&store, &KEROSENE).join("Kerosene").join("settings.ini").is_file());
        // Twice is harmless.
        migrate(&store).unwrap();
        assert_eq!(state_in(&store).choice, "kerosene");
        let _ = std::fs::remove_dir_all(store);
    }

    #[test]
    fn should_uninstall_one_menu_from_the_store_and_every_version_and_fall_back_to_off() {
        let (store, version) = (scratch("un-store"), scratch("un-version"));
        put(&store, &BOGDY);
        choose_in(&store, "bogdy").unwrap();
        sync_into(&store, &version).unwrap();
        let st = uninstall_in(&store, &BOGDY, &[version.clone()]).unwrap();
        assert_eq!(st.choice, OFF);
        assert!(!menu_dir(&store, &BOGDY).exists());
        assert!(!version.join("mods").join("BogdyMenu.asi").exists() && !version.join("mods").join("BogdyMenu").exists());
        let _ = std::fs::remove_dir_all(store);
        let _ = std::fs::remove_dir_all(version);
    }
}
