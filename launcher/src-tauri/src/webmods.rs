//! The community mods list of portwatch-vi.xyz (`/data/mods.json`, public, kept up to date by its owner) and
//! their downloads from each mod's own GitHub repository.
//!
//! The list is read each time the Mods page opens (a copy is kept for when there is no internet). A download is
//! the latest release's first zip, checked against the SHA-256 GitHub publishes for it, unpacked into the
//! launcher's own `webmods` folder (never into the game): what a mod does inside the game is the mod's
//! author's work, so the page says so and links the source.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::Digest;

const LIST_URL: &str = "https://portwatch-vi.xyz/data/mods.json";
const MAX_ZIP: u64 = 200 * 1024 * 1024;

#[derive(Serialize, Deserialize, Clone, Default)]
pub struct Entry {
    pub id: String,
    pub name: String,
    pub repo: String,
    pub category: String,
    pub description: String,
    pub likes: u32,
    /// Names of the builds it was reported to work on.
    pub works: Vec<String>,
}

#[derive(Serialize, Deserialize, Default)]
pub struct List {
    pub updated: String,
    pub mods: Vec<Entry>,
    /// Set when this is the kept copy, not a fresh read.
    #[serde(default)]
    pub offline: bool,
}

#[derive(Serialize, Default)]
pub struct Installed {
    pub id: String,
    pub tag: String,
    pub folder: String,
}

pub fn safe_repo(repo: &str) -> bool {
    let mut parts = repo.split('/');
    let ok = |p: &str| !p.is_empty() && p.len() <= 100 && p.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'));
    matches!((parts.next(), parts.next(), parts.next()), (Some(a), Some(b), None) if ok(a) && ok(b) && a != "." && b != "." && !a.starts_with('.') && !b.starts_with('.'))
}

fn safe_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 80 && id.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
}

fn parse(text: &str) -> Result<List, String> {
    let v: serde_json::Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let updated = v["updated"].as_str().unwrap_or_default().to_string();
    let mods = v["mods"]
        .as_array()
        .ok_or("the list has no mods")?
        .iter()
        .filter_map(|m| {
            let (id, repo) = (m["id"].as_str()?, m["repo"].as_str()?);
            if !safe_id(id) || !safe_repo(repo) {
                return None;
            }
            let text = |k: &str| m["gh"][k].as_str().unwrap_or_default().chars().take(400).collect::<String>();
            Some(Entry {
                id: id.into(),
                name: m["name"].as_str().unwrap_or(id).chars().take(80).collect(),
                repo: repo.into(),
                category: m["category"].as_str().unwrap_or_default().chars().take(40).collect(),
                description: if text("lead").is_empty() { text("description") } else { text("lead") },
                likes: m["likes"].as_u64().unwrap_or(0).min(u64::from(u32::MAX)) as u32,
                works: m["works"].as_array().map(|w| w.iter().filter_map(|b| b["name"].as_str().map(|s| s.chars().take(40).collect())).collect()).unwrap_or_default(),
            })
        })
        .collect();
    Ok(List { updated, mods, offline: false })
}

fn cache_file(store: &Path) -> PathBuf {
    store.join("webmods-list.json")
}

/// The list from the site, else the copy kept from the last time.
pub async fn list(client: &reqwest::Client, store: &Path) -> Result<List, String> {
    let fresh = async {
        let r = client.get(LIST_URL).header("Cache-Control", "no-cache").send().await.map_err(|e| e.to_string())?;
        if !r.status().is_success() {
            return Err(format!("the site answered {}", r.status()));
        }
        let text = r.text().await.map_err(|e| e.to_string())?;
        if text.len() > 2_000_000 {
            return Err("unexpected list".to_string());
        }
        let list = parse(&text)?;
        let _ = std::fs::create_dir_all(store);
        let _ = std::fs::write(cache_file(store), serde_json::to_string(&list).unwrap_or_default());
        Ok(list)
    }
    .await;
    match fresh {
        Ok(l) => Ok(l),
        Err(e) => {
            let kept = std::fs::read_to_string(cache_file(store)).map_err(|_| e)?;
            let mut l: List = serde_json::from_str(&kept).map_err(|e| e.to_string())?;
            l.offline = true;
            Ok(l)
        }
    }
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    size: u64,
    browser_download_url: String,
    digest: Option<String>,
}
#[derive(Deserialize)]
struct Release {
    tag_name: String,
    assets: Vec<Asset>,
}

fn mod_dir(store: &Path, id: &str) -> PathBuf {
    store.join("webmods").join(id)
}

/// What is downloaded of each mod: its folder and release tag.
pub fn installed(store: &Path) -> Vec<Installed> {
    let Ok(dir) = std::fs::read_dir(store.join("webmods")) else { return Vec::new() };
    dir.flatten()
        .filter_map(|e| {
            let id = e.file_name().to_string_lossy().into_owned();
            let tag = std::fs::read_to_string(e.path().join("TAG.txt")).ok()?.trim().to_string();
            safe_id(&id).then(|| Installed { id, tag, folder: e.path().display().to_string() })
        })
        .collect()
}

pub fn folder(store: &Path, id: &str) -> Result<PathBuf, String> {
    if !safe_id(id) {
        return Err("invalid mod".into());
    }
    let d = mod_dir(store, id);
    d.is_dir().then_some(d).ok_or_else(|| "not downloaded".into())
}

pub fn remove(store: &Path, id: &str) -> Result<(), String> {
    let d = folder(store, id)?;
    std::fs::remove_dir_all(d).map_err(|e| e.to_string())
}

/// Downloads the latest release of a mod of the list (by its id), checked against the digest GitHub publishes.
pub async fn download(client: &reqwest::Client, store: &Path, entry: &Entry) -> Result<Installed, String> {
    if !safe_id(&entry.id) || !safe_repo(&entry.repo) {
        return Err("invalid mod".into());
    }
    let url = format!("https://api.github.com/repos/{}/releases/latest", entry.repo);
    let r = client.get(url).header("Accept", "application/vnd.github+json").send().await.map_err(|e| e.to_string())?;
    if r.status() == reqwest::StatusCode::NOT_FOUND {
        return Err("this mod has no release yet: open its GitHub page".into());
    }
    if !r.status().is_success() {
        return Err(format!("GitHub answered {}", r.status()));
    }
    let release: Release = r.json().await.map_err(|e| e.to_string())?;
    let prefix = format!("https://github.com/{}/releases/download/", entry.repo);
    let (asset, want) = release
        .assets
        .iter()
        .filter(|a| a.name.to_ascii_lowercase().ends_with(".zip") && a.size <= MAX_ZIP && a.browser_download_url.starts_with(&prefix))
        .find_map(|a| Some((a, a.digest.as_deref()?.strip_prefix("sha256:")?.to_ascii_lowercase())))
        .ok_or("the latest release has no zip with a published SHA-256: open its GitHub page")?;
    let r = client.get(&asset.browser_download_url).send().await.map_err(|e| e.to_string())?;
    if !r.status().is_success() {
        return Err(format!("GitHub answered {}", r.status()));
    }
    let bytes = r.bytes().await.map_err(|e| e.to_string())?;
    if bytes.len() as u64 > MAX_ZIP || hex::encode(sha2::Sha256::digest(&bytes)) != want {
        return Err("the download does not match the SHA-256 GitHub published".into());
    }
    let dir = mod_dir(store, &entry.id);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    unpack(&bytes, &dir)?;
    std::fs::write(dir.join("TAG.txt"), &release.tag_name).map_err(|e| e.to_string())?;
    Ok(Installed { id: entry.id.clone(), tag: release.tag_name, folder: dir.display().to_string() })
}

/// Unpacks into `dir`, only the files whose path stays inside it (no `..`, no drive, no absolute path).
fn unpack(bytes: &[u8], dir: &Path) -> Result<(), String> {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(|e| e.to_string())?;
    if zip.len() > 5000 {
        return Err("unexpected zip".into());
    }
    let mut total = 0u64;
    for i in 0..zip.len() {
        let mut f = zip.by_index(i).map_err(|e| e.to_string())?;
        let Some(rel) = f.enclosed_name() else { continue };
        let out = dir.join(rel);
        if f.is_dir() {
            std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
            continue;
        }
        total += f.size();
        if total > 600 * 1024 * 1024 {
            return Err("unexpected zip".into());
        }
        if let Some(p) = out.parent() {
            std::fs::create_dir_all(p).map_err(|e| e.to_string())?;
        }
        let mut file = std::fs::File::create(&out).map_err(|e| e.to_string())?;
        std::io::copy(&mut f, &mut file).map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_keep_only_safe_entries_when_the_list_has_odd_ones() {
        let l = parse(r#"{"updated":"x","mods":[
            {"id":"a-b","name":"A","repo":"o/r","category":"c","likes":2,"works":[{"name":"X"}],"gh":{"lead":"hi"}},
            {"id":"../x","name":"B","repo":"o/r"},
            {"id":"c","name":"C","repo":"o/../r"},
            {"id":"d","name":"D","repo":"https://evil/x"}]}"#)
        .unwrap();
        assert_eq!(l.mods.len(), 1);
        assert_eq!(l.mods[0].description, "hi");
        assert_eq!(l.mods[0].works, ["X"]);
    }
}
