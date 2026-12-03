//! The launcher replaces itself with the newest published one, when the player says so: the file
//! comes from this repository's releases alone and must match the SHA-256 GitHub gives for it.
//! Windows lets a running program be renamed, so the old one steps aside and is deleted by the new.

use std::path::{Path, PathBuf};

/// The file of a launcher release.
pub const ASSET: &str = "VIctory-Bogdy-Launcher.exe";
/// No launcher is near this big: a download that is ends.
pub const MOST: u64 = 200 << 20;

/// `1.2.3` of a tag `launcher-v1.2.3`.
pub fn version_of(tag: &str) -> Option<(u32, u32, u32)> {
    let mut parts = tag.strip_prefix("launcher-v")?.split('.').map(|p| p.parse::<u32>().ok());
    let version = (parts.next()??, parts.next()??, parts.next()??);
    parts.next().is_none().then_some(version)
}

/// Whether `url` is a download of this repository's releases.
pub fn from_our_releases(url: &str, github: &str) -> bool {
    url.starts_with(&format!("{github}/releases/download/launcher-v")) && url.ends_with(ASSET) && !url.contains("..")
}

/// GitHub's `sha256:<hex>` as lower-case hex.
pub fn sha_of(digest: &str) -> Option<String> {
    let hex = digest.strip_prefix("sha256:")?;
    (hex.len() == 64 && hex.bytes().all(|b| b.is_ascii_hexdigit())).then(|| hex.to_ascii_lowercase())
}

/// Where the program being replaced waits to be deleted.
pub fn old_of(program: &Path) -> PathBuf {
    program.with_extension("old")
}

/// Where the new program is put until it is checked: beside the old one, so that the swap is a rename.
pub fn new_of(program: &Path) -> PathBuf {
    program.with_extension("new")
}

/// Puts the checked `new` in the place of `program`; if it cannot, `program` is as it was.
pub fn swap(program: &Path, new: &Path) -> Result<(), String> {
    let old = old_of(program);
    let _ = std::fs::remove_file(&old);
    std::fs::rename(program, &old).map_err(|e| e.to_string())?;
    if let Err(e) = std::fs::rename(new, program) {
        std::fs::rename(&old, program).map_err(|back| format!("{e}; {back}"))?;
        return Err(e.to_string());
    }
    Ok(())
}

/// Deletes the program the last update replaced (it may still be closing), in a thread of its own.
pub fn clean() {
    let Ok(program) = std::env::current_exe() else { return };
    let old = old_of(&program);
    if old.is_file() {
        std::thread::spawn(move || {
            for _ in 0..20 {
                if std::fs::remove_file(&old).is_ok() {
                    return;
                }
                std::thread::sleep(std::time::Duration::from_millis(500));
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_read_only_launcher_versions() {
        assert_eq!(version_of("launcher-v0.1.8"), Some((0, 1, 8)));
        for bad in ["v0.2.0-beta.18", "launcher-v1.2", "launcher-v1.2.3.4", "launcher-v1.2.x"] {
            assert_eq!(version_of(bad), None, "{bad}");
        }
    }

    #[test]
    fn should_take_downloads_of_our_releases_only() {
        let github = "https://github.com/ByBogdy/victory-bogdy";
        assert!(from_our_releases(&format!("{github}/releases/download/launcher-v0.1.9/{ASSET}"), github));
        for bad in [
            format!("https://example.com/releases/download/launcher-v0.1.9/{ASSET}"),
            format!("{github}/releases/download/launcher-v0.1.9/other.exe"),
            format!("{github}/releases/download/launcher-v0.1.9/../../x/{ASSET}"),
            format!("http://github.com/ByBogdy/victory-bogdy/releases/download/launcher-v0.1.9/{ASSET}"),
        ] {
            assert!(!from_our_releases(&bad, github), "{bad}");
        }
    }

    #[test]
    fn should_take_a_whole_sha256_only() {
        assert_eq!(sha_of(&format!("sha256:{}", "AB".repeat(32))), Some("ab".repeat(32)));
        assert_eq!(sha_of("sha256:abcd"), None);
        assert_eq!(sha_of(&"a".repeat(64)), None);
        assert_eq!(sha_of(&format!("sha256:{}", "zz".repeat(32))), None);
    }

    #[test]
    fn should_swap_the_program_or_leave_it() {
        let dir = std::env::temp_dir().join(format!("victory-launcher-swap-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let program = dir.join("launcher.exe");
        std::fs::write(&program, "one").unwrap();
        assert!(swap(&program, &new_of(&program)).is_err());
        assert_eq!(std::fs::read_to_string(&program).unwrap(), "one");
        std::fs::write(new_of(&program), "two").unwrap();
        swap(&program, &new_of(&program)).unwrap();
        assert_eq!(std::fs::read_to_string(&program).unwrap(), "two");
        assert_eq!(std::fs::read_to_string(old_of(&program)).unwrap(), "one");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
