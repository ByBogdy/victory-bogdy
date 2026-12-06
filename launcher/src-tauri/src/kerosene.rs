// SPDX-License-Identifier: GPL-3.0-or-later
//! Kerosene, a story-mode mod menu (MIT, github.com/ACDevkit/Kerosene) on ViceHook: optional,
//! off until the player installs it from the Mods page. Never bundled: the launcher fetches the
//! official release's `-victory-darner.zip` from GitHub, checks its SHA-256 against the digest
//! GitHub publishes for that asset and keeps it, and unpacks the zip's `mods\` folder into
//! `%LOCALAPPDATA%\VIctoryBogdy\mods`. The engine reads `.asi`/`.dll` from `<program>\mods` (and has
//! no switch for another folder that the start script keeps: it clears every `BOGDY_*`), so each
//! start copies the menu into the version's own `mods` folder when it is on and takes its two
//! libraries out when it is off. The menu opens with F2 (`Kerosene\settings.ini`, `menu_key`).

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

const REPO: &str = "ACDevkit/Kerosene";
/// The zip for emulators with a mods folder of their own (VIctory, foxhound, darner): ours.
const ASSET_SUFFIX: &str = "-victory-darner.zip";
const RECORD: &str = "kerosene.json";
/// What a start copied into a version's `mods` folder (taken out again when the menu is off).
const COPIED: &str = ".victory-launcher-kerosene.txt";
/// The libraries the engine loads; the `Kerosene` folder beside them only holds data.
const LIBRARIES: [&str; 2] = ["Kerosene.asi", "ViceHook.dll"];
const MAX_ZIP: u64 = 64 << 20;
pub const MENU_KEY: &str = "F2";

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Record {
    pub tag: String,
    pub asset: String,
    pub sha256: String,
    pub enabled: bool,
}

#[derive(Serialize, Clone, Debug)]
pub struct State {
    pub installed: bool,
    pub enabled: bool,
    pub tag: String,
    pub sha256: String,
    pub dir: String,
    pub menu_key: &'static str,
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

fn read_record(store: &Path) -> Option<Record> {
    serde_json::from_str(&std::fs::read_to_string(store.join(RECORD)).ok()?).ok()
}

fn write_record(store: &Path, r: &Record) -> Result<(), String> {
    std::fs::create_dir_all(store).map_err(|e| e.to_string())?;
    crate::write_atomic(&store.join(RECORD), serde_json::to_string_pretty(r).map_err(|e| e.to_string())?.as_bytes())
}

fn installed_in(store: &Path) -> bool {
    LIBRARIES.iter().all(|f| store.join(f).is_file())
}

pub fn state() -> Result<State, String> {
    let store = store()?;
    let r = read_record(&store).unwrap_or_default();
    let installed = installed_in(&store);
    Ok(State { installed, enabled: installed && r.enabled, tag: r.tag, sha256: r.sha256, dir: store.display().to_string(), menu_key: MENU_KEY })
}

/// The release's zip for us, with the SHA-256 GitHub published for it (`sha256:<64 hex>`).
fn pick(r: &Release) -> Option<(&Asset, String)> {
    r.assets.iter().filter(|a| a.name.starts_with("Kerosene-") && a.name.ends_with(ASSET_SUFFIX)).find_map(|a| {
        let hex = a.digest.as_deref()?.strip_prefix("sha256:")?.to_ascii_lowercase();
        (hex.len() == 64 && hex.chars().all(|c| c.is_ascii_hexdigit())).then_some((a, hex))
    })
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

fn set_menu_key(store: &Path) -> Result<(), String> {
    let ini = store.join("Kerosene").join("settings.ini");
    let old = std::fs::read_to_string(&ini).unwrap_or_default();
    std::fs::create_dir_all(store.join("Kerosene")).map_err(|e| e.to_string())?;
    std::fs::write(&ini, with_menu_key(&old, MENU_KEY)).map_err(|e| e.to_string())
}

/// Unpacks the zip's `mods\` folder into `store` (nothing else of it; no path outside `store`).
fn unpack_mods(bytes: &[u8], store: &Path) -> Result<usize, String> {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(|e| e.to_string())?;
    let mut files = 0;
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i).map_err(|e| e.to_string())?;
        let Some(path) = entry.enclosed_name() else { continue };
        let Ok(rest) = path.strip_prefix("mods") else { continue };
        if rest.as_os_str().is_empty() {
            continue;
        }
        let to = store.join(rest);
        if entry.is_dir() {
            std::fs::create_dir_all(&to).map_err(|e| e.to_string())?;
            continue;
        }
        // The player's own settings stay over an update.
        if rest == Path::new("Kerosene").join("settings.ini") && to.is_file() {
            continue;
        }
        if let Some(parent) = to.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let mut out = std::fs::File::create(&to).map_err(|e| e.to_string())?;
        std::io::copy(&mut entry, &mut out).map_err(|e| e.to_string())?;
        files += 1;
    }
    if !installed_in(store) {
        return Err("the Kerosene zip lacks Kerosene.asi or ViceHook.dll".into());
    }
    Ok(files)
}

fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::Digest;
    hex::encode(sha2::Sha256::digest(bytes))
}

/// Fetches, checks and installs the latest official release; the menu is on afterwards.
pub async fn install(client: &reqwest::Client) -> Result<State, String> {
    let url = format!("https://api.github.com/repos/{REPO}/releases/latest");
    let r = client.get(url).header("Accept", "application/vnd.github+json").send().await.map_err(|e| e.to_string())?;
    if !r.status().is_success() {
        return Err(format!("GitHub answered {}", r.status()));
    }
    let release: Release = r.json().await.map_err(|e| e.to_string())?;
    let (asset, want) = pick(&release).ok_or("the latest Kerosene release has no checked zip for VIctory")?;
    let (asset_name, tag) = (asset.name.clone(), release.tag_name.clone());
    if asset.size > MAX_ZIP || !asset.browser_download_url.starts_with("https://github.com/ACDevkit/Kerosene/releases/download/") {
        return Err("unexpected Kerosene download".into());
    }
    let r = client.get(&asset.browser_download_url).send().await.map_err(|e| e.to_string())?;
    if !r.status().is_success() {
        return Err(format!("GitHub answered {}", r.status()));
    }
    let bytes = r.bytes().await.map_err(|e| e.to_string())?;
    let got = sha256_hex(&bytes);
    if got != want {
        return Err(format!("SHA-256 mismatch: {got} instead of {want}"));
    }
    let store = store()?;
    std::fs::create_dir_all(&store).map_err(|e| e.to_string())?;
    unpack_mods(&bytes, &store)?;
    set_menu_key(&store)?;
    write_record(&store, &Record { tag, asset: asset_name, sha256: got, enabled: true })?;
    state()
}

pub fn set_enabled(on: bool) -> Result<State, String> {
    let store = store()?;
    let mut r = read_record(&store).ok_or("Kerosene is not installed")?;
    r.enabled = on;
    write_record(&store, &r)?;
    state()
}

/// Removes the menu from the launcher's folder and from every version it was copied into.
pub fn uninstall(version_dirs: &[PathBuf]) -> Result<State, String> {
    for dir in version_dirs {
        remove_from(dir, true)?;
    }
    let store = store()?;
    for f in LIBRARIES.iter().chain([RECORD].iter()) {
        let _ = std::fs::remove_file(store.join(f));
    }
    if store.join("Kerosene").is_dir() {
        std::fs::remove_dir_all(store.join("Kerosene")).map_err(|e| e.to_string())?;
    }
    state()
}

/// Takes the copied menu out of a version's `mods` folder: its libraries, and with `all` its data too.
fn remove_from(version_dir: &Path, all: bool) -> Result<(), String> {
    let mods = version_dir.join("mods");
    if !mods.join(COPIED).is_file() {
        return Ok(());
    }
    for f in LIBRARIES {
        let p = mods.join(f);
        if p.is_file() {
            std::fs::remove_file(&p).map_err(|e| format!("{}: {e}", p.display()))?;
        }
    }
    if all {
        if mods.join("Kerosene").is_dir() {
            std::fs::remove_dir_all(mods.join("Kerosene")).map_err(|e| e.to_string())?;
        }
        let _ = std::fs::remove_file(mods.join(COPIED));
    }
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

/// Before a start: the menu into `<version>\mods` when it is on, its libraries out when it is off.
pub fn sync_into(store: &Path, version_dir: &Path) -> Result<(), String> {
    let on = installed_in(store) && read_record(store).is_some_and(|r| r.enabled);
    if !on {
        return remove_from(version_dir, false);
    }
    let mods = version_dir.join("mods");
    std::fs::create_dir_all(&mods).map_err(|e| e.to_string())?;
    for f in LIBRARIES {
        std::fs::copy(store.join(f), mods.join(f)).map_err(|e| e.to_string())?;
    }
    if store.join("Kerosene").is_dir() {
        copy_tree(&store.join("Kerosene"), &mods.join("Kerosene"), true).map_err(|e| e.to_string())?;
    }
    std::fs::write(mods.join(COPIED), LIBRARIES.join("\r\n")).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("victory-launcher-kerosene-{name}-{}", std::process::id()));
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

    #[test]
    fn should_pick_only_the_victory_zip_with_a_published_sha256() {
        let a = |name: &str, digest: Option<&str>| Asset { name: name.into(), browser_download_url: String::new(), size: 1, digest: digest.map(String::from) };
        let good = format!("sha256:{}", "B7".repeat(32));
        let r = Release {
            tag_name: "v0.8.1-alpha".into(),
            assets: vec![a("Kerosene-0.8.1-alpha-larp.zip", Some(&good)), a("Kerosene-0.8.1-alpha-victory-darner.zip", Some(&good))],
        };
        let (asset, sha) = pick(&r).unwrap();
        assert_eq!(asset.name, "Kerosene-0.8.1-alpha-victory-darner.zip");
        assert_eq!(sha, "b7".repeat(32));
        let none = Release { tag_name: "x".into(), assets: vec![a("Kerosene-1-victory-darner.zip", None), a("Kerosene-1-victory-darner.zip", Some("sha256:zz"))] };
        assert!(pick(&none).is_none(), "no digest, no install");
    }

    #[test]
    fn should_set_menu_key_f2_and_keep_the_other_lines() {
        assert_eq!(with_menu_key("", "F2"), "menu_key=F2\r\n");
        assert_eq!(with_menu_key("theme_file=a\nmenu_key = F7\nghost_key=F9", "F2"), "theme_file=a\r\nghost_key=F9\r\nmenu_key=F2\r\n");
    }

    #[test]
    fn should_unpack_only_the_mods_folder_and_refuse_paths_outside() {
        let store = scratch("unpack");
        let bytes = zip_of(&[
            ("INSTALL.txt", b"x"),
            ("mods/Kerosene.asi", b"asi"),
            ("mods/ViceHook.dll", b"dll"),
            ("mods/Kerosene/peds.txt", b"p"),
            ("mods/../../evil.txt", b"e"),
        ]);
        assert_eq!(unpack_mods(&bytes, &store).unwrap(), 3);
        assert!(!store.join("INSTALL.txt").exists());
        assert!(!store.parent().unwrap().join("evil.txt").exists());
        assert_eq!(std::fs::read(store.join("Kerosene").join("peds.txt")).unwrap(), b"p");
        assert!(unpack_mods(&zip_of(&[("mods/Kerosene.asi", b"a")]), &scratch("half")).is_err(), "without ViceHook.dll");
        let _ = std::fs::remove_dir_all(store);
    }

    #[test]
    fn should_copy_the_menu_into_the_version_when_on_and_take_its_libraries_out_when_off() {
        let (store, version) = (scratch("store"), scratch("version"));
        for f in LIBRARIES {
            std::fs::write(store.join(f), f).unwrap();
        }
        std::fs::create_dir_all(store.join("Kerosene")).unwrap();
        std::fs::write(store.join("Kerosene").join("settings.ini"), "menu_key=F2").unwrap();
        // Not on: nothing copied, and a player's own mods are never touched.
        std::fs::create_dir_all(version.join("mods")).unwrap();
        std::fs::write(version.join("mods").join("Other.asi"), "o").unwrap();
        sync_into(&store, &version).unwrap();
        assert!(!version.join("mods").join("Kerosene.asi").exists());
        write_record(&store, &Record { enabled: true, ..Default::default() }).unwrap();
        sync_into(&store, &version).unwrap();
        assert!(LIBRARIES.iter().all(|f| version.join("mods").join(f).is_file()));
        // The player's settings in the version stay over the next start.
        std::fs::write(version.join("mods").join("Kerosene").join("settings.ini"), "menu_key=F3").unwrap();
        sync_into(&store, &version).unwrap();
        assert_eq!(std::fs::read_to_string(version.join("mods").join("Kerosene").join("settings.ini")).unwrap(), "menu_key=F3");
        write_record(&store, &Record { enabled: false, ..Default::default() }).unwrap();
        sync_into(&store, &version).unwrap();
        assert!(LIBRARIES.iter().all(|f| !version.join("mods").join(f).exists()));
        assert!(version.join("mods").join("Other.asi").is_file());
        remove_from(&version, true).unwrap();
        assert!(!version.join("mods").join("Kerosene").exists() && version.join("mods").join("Other.asi").is_file());
        let _ = std::fs::remove_dir_all(store);
        let _ = std::fs::remove_dir_all(version);
    }
}
