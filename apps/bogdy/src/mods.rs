//! Native mod DLL/ASI loader and MFG Unlocker loader for `bogdy`.
//!
//! - `BOGDY_MFG_UNLOCKER=1` (NVIDIA only, V2.0): loads the player-placed `mfg\winmm.dll` (MFG Unlocker,
//!   third-party, unsupported)
//!   before the D3D12 device or Streamline initializes, unlocking DLSS Frame Generation / MFG
//!   on RTX 30-series GPUs.
//! - Built-in `mods\` loader: loads every `.dll` / `.asi` in `<bogdy-root>\mods`, `<exe-dir>\mods`,
//!   and `%LOCALAPPDATA%\bogdy\mods` (deduplicated by filename). Set `BOGDY_NO_MODS=1` to disable.
//! - A `winmm.dll` proxy beside `bogdy.exe`: `winmm.dll` is delay-loaded (`build.rs`), so it is
//!   loaded here, first, by its full path, instead of while Windows starts the process (the
//!   log and the run summary say which `winmm.dll` was loaded and from where).
//! - `BOGDY_HOST_NAME=<file name>` (`host_name`): the main module goes by that name while all of
//!   the above load, for mods that only start in a host program they know.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

static MFG_LOADED: AtomicBool = AtomicBool::new(false);

pub fn mfg_loaded() -> bool {
    MFG_LOADED.load(Ordering::Relaxed)
}

#[cfg(windows)]
fn load_library(path: &Path) -> Result<(), u32> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Foundation::GetLastError;
    use windows_sys::Win32::System::LibraryLoader::LoadLibraryW;

    let wide: Vec<u16> = path.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
    // SAFETY: NUL-terminated UTF-16 path.
    let handle = unsafe { LoadLibraryW(wide.as_ptr()) };
    if handle.is_null() {
        Err(unsafe { GetLastError() })
    } else {
        Ok(())
    }
}

#[cfg(not(windows))]
fn load_library(_path: &Path) -> Result<(), u32> {
    Err(0)
}

/// `BOGDY_MFG_UNLOCKER=1`: the player asks for the third-party MFG Unlocker.
fn mfg_asked(value: Option<&str>) -> bool {
    value.is_some_and(|v| v.trim() == "1")
}

/// VIctory Bogdy V2.0: the only place MFG Unlocker is taken from: `mfg\winmm.dll`
/// beside the program, where the player put it. Nothing of it ships with
/// VIctory Bogdy, nor is it downloaded or named from anywhere.
fn mfg_dll(exe: Option<&Path>) -> Option<PathBuf> {
    exe?.parent().map(|bin| bin.join("mfg").join("winmm.dll"))
}

/// Loads MFG Unlocker before D3D12 / NGX initialization, when the player asks
/// for it (`BOGDY_MFG_UNLOCKER=1`, default off), the card is NVIDIA's and the
/// player placed `<exe>\mfg\winmm.dll`. Never on AMD or any other card.
pub fn load_mfg() {
    if !mfg_asked(std::env::var("BOGDY_MFG_UNLOCKER").ok().as_deref()) {
        return;
    }
    if !bogdy_hle::vendor::is_nvidia() {
        tracing::warn!("BOGDY_MFG_UNLOCKER=1 is for NVIDIA cards only: not loaded on this card");
        return;
    }
    let Some(dll) = mfg_dll(std::env::current_exe().ok().as_deref()).filter(|p| p.is_file()) else {
        tracing::warn!("BOGDY_MFG_UNLOCKER=1 set, but there is no mfg\\winmm.dll beside the program: not loaded");
        return;
    };
    tracing::warn!(
        path = %dll.display(),
        "MFG Unlocker: a THIRD-PARTY program the player placed, not part of VIctory Bogdy and not supported by it; \
         loading it (BOGDY_MFG_UNLOCKER=0 turns it off; report problems without it first)"
    );
    match load_library(&dll) {
        Ok(()) => {
            MFG_LOADED.store(true, Ordering::Relaxed);
            tracing::info!(path = %dll.display(), "MFG Unlocker loaded (Backspace opens its menu)");
            eprintln!("MFG Unlocker (third-party, unsupported) loaded ({}). Backspace opens its menu.", dll.display());
        }
        Err(code) => {
            tracing::warn!(path = %dll.display(), error = code, "MFG Unlocker failed to load");
            eprintln!("MFG Unlocker did not load (Windows error {code}): running without it.");
        }
    }
}

#[cfg(test)]
mod mfg_tests {
    use super::{mfg_asked, mfg_dll};

    #[test]
    fn should_be_off_unless_asked_with_1() {
        assert!(!mfg_asked(None));
        assert!(!mfg_asked(Some("0")));
        assert!(!mfg_asked(Some("yes")));
        assert!(mfg_asked(Some(" 1 ")));
    }

    #[test]
    fn should_look_only_in_the_programs_mfg_folder() {
        let exe = std::path::Path::new(r"C:\Games\VIctory\bin\victory-amd.exe");
        assert_eq!(mfg_dll(Some(exe)).unwrap(), std::path::Path::new(r"C:\Games\VIctory\bin\mfg\winmm.dll"));
        assert_eq!(mfg_dll(None), None);
    }
}
/// Loads `.dll` and `.asi` mods from `<bogdy-root>\mods`, `<exe-dir>\mods`, and `%LOCALAPPDATA%\bogdy\mods`.
pub fn load_mods() {
    if std::env::var("BOGDY_NO_MODS").is_ok_and(|v| v.trim() == "1") {
        return;
    }
    let mut dirs = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(bin_dir) = exe.parent() {
            if let Some(root) = bin_dir.parent() {
                dirs.push(root.join("mods"));
            }
            dirs.push(bin_dir.join("mods"));
        }
    }
    if let Some(local) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) {
        dirs.push(local.join("bogdy").join("mods"));
    }

    let mut seen_names: HashSet<String> = HashSet::new();
    let mut dlls: Vec<PathBuf> = Vec::new();

    for dir in dirs {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        let mut found: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                p.is_file()
                    && p.extension().is_some_and(|ext| {
                        ext.eq_ignore_ascii_case("dll") || ext.eq_ignore_ascii_case("asi")
                    })
            })
            .collect();
        found.sort();
        for path in found {
            if let Some(file_name) = path.file_name().map(|n| n.to_string_lossy().to_ascii_lowercase()) {
                if seen_names.insert(file_name) {
                    dlls.push(path);
                }
            }
        }
    }

    for dll in dlls {
        let name = dll
            .file_stem()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        match load_library(&dll) {
            Ok(()) => {
                tracing::info!(mod_name = %name, path = %dll.display(), "mod loaded");
                eprintln!("Mod {name} loaded ({}).", dll.display());
            }
            Err(code) => {
                tracing::warn!(mod_name = %name, path = %dll.display(), error = code, "mod failed to load");
                eprintln!("Mod {name} did not load (Windows error {code}): running without it.");
            }
        }
    }
}

/// Loads `winmm.dll` (a proxy beside `bogdy.exe`, else Windows' own), MFG
/// Unlocker and `mods\`, in that order. `host` (from `host_name::apply`,
/// called before anything else that can load a mod) is dropped, and the main
/// module's real name back, when they are loaded.
pub fn load_all(host: crate::host_name::Guard) {
    load_winmm(host.shown_as());
    load_mfg();
    load_mods();
    drop(host);
}

/// Loads (or finds) `winmm.dll` and says which one it is: the proxy beside
/// `bogdy.exe`, loaded by its full path, or Windows' own. A library loaded
/// earlier (NVIDIA's, for one) may already have pulled the proxy in.
#[cfg(windows)]
fn load_winmm(host_name: Option<&str>) {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::System::LibraryLoader::{GetModuleFileNameW, GetModuleHandleW, LoadLibraryW};
    use windows_sys::Win32::System::SystemInformation::GetSystemDirectoryW;

    fn wide(s: &std::ffi::OsStr) -> Vec<u16> {
        s.encode_wide().chain(Some(0)).collect()
    }
    let beside = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|d| d.join("winmm.dll")))
        .filter(|p| p.is_file());
    let name = wide("winmm.dll".as_ref());
    // SAFETY: NUL-terminated name.
    let mut module = unsafe { GetModuleHandleW(name.as_ptr()) };
    let already = !module.is_null();
    if module.is_null() {
        let target = beside.as_ref().map_or(name.clone(), |p| wide(p.as_os_str()));
        // SAFETY: NUL-terminated path or name.
        module = unsafe { LoadLibraryW(target.as_ptr()) };
    }
    if module.is_null() {
        tracing::warn!("winmm.dll did not load");
        eprintln!("mods: winmm.dll did not load.");
        return;
    }
    let mut path = [0u16; 520];
    // SAFETY: our own buffer and its length.
    let n = unsafe { GetModuleFileNameW(module, path.as_mut_ptr(), path.len() as u32) };
    let path = String::from_utf16_lossy(&path[..n as usize]);
    let mut system = [0u16; 260];
    // SAFETY: our own buffer and its length.
    let n = unsafe { GetSystemDirectoryW(system.as_mut_ptr(), system.len() as u32) };
    let system = String::from_utf16_lossy(&system[..n as usize]).to_ascii_lowercase();
    let is_system = path.to_ascii_lowercase().starts_with(&system);
    let kind = if is_system { "Windows' own" } else { "proxy beside bogdy" };
    let when = if already { "already loaded at startup" } else { "loaded now" };
    let host = host_name.map_or("real name".to_owned(), |n| format!("shown as {n}"));
    tracing::info!(path = %path, kind, when, host = %host, "winmm.dll");
    println!("mods           winmm.dll: {path} ({kind}, {when}); program {host} while it loaded");
    if is_system && beside.is_some() {
        tracing::warn!("a winmm.dll beside bogdy.exe exists, but Windows' own is the one loaded");
        println!("mods           winmm.dll beside bogdy.exe NOT in use: Windows' own was loaded first");
    }
}

#[cfg(not(windows))]
fn load_winmm(_host_name: Option<&str>) {}
