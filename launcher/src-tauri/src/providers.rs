// SPDX-License-Identifier: GPL-3.0-or-later
//! The libraries a start may lack and the launcher can fetch from their makers,
//! when the player says so:
//! - AMD's FSR SDK (upscaling, frame generation): the version's own
//!   `scripts/INSTALL_AMD_FSR.ps1` downloads it from AMD's pinned official
//!   repository and checks its SHA-256 and AMD's signature.
//! - Microsoft's Direct3D 12 runtime (Agility SDK 1.614.1) for Windows 10,
//!   whose own stops below shader model 6.6: from Microsoft's NuGet package,
//!   package and file checked against pinned SHA-256 values, and put in the
//!   version's own `D3D12` folder. Windows' own files are never touched.

use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::{Path, PathBuf};

const FSR_FILES: [&str; 3] = ["amd_fidelityfx_loader_dx12.dll", "amd_fidelityfx_upscaler_dx12.dll", "amd_fidelityfx_framegeneration_dx12.dll"];

const D3D12_URL: &str = "https://www.nuget.org/api/v2/package/Microsoft.Direct3D.D3D12/1.614.1";
const D3D12_PACKAGE: &str = "9880aa91602dd51dd6cf7911a2bca7a2323513b15338573cde014b3356eeaff2";
const D3D12_ENTRY: &str = "build/native/bin/x64/D3D12Core.dll";
const D3D12_FILE: &str = "8a23d826b25b4329522ff451cb52b7f2b34d7f2913cfeb878371ce8bd765fe2d";

/// Pictures of the F1 menu that use AMD FSR, the only ones with frame generation.
pub fn picture_has_fsr(picture: &str) -> bool {
    matches!(picture, "series-s-fsr" | "1080p-fsr")
}

/// Where the release's script looks for AMD's SDK.
pub fn fsr_dir(local: &Path) -> PathBuf {
    local.join("VIctoryBogdy").join("providers").join("fidelityfx-v2.4.0")
}

/// Whether a library of AMD's SDK is not there.
pub fn fsr_missing(dir: &Path) -> bool {
    FSR_FILES.iter().any(|f| !std::fs::metadata(dir.join(f)).is_ok_and(|m| m.is_file() && m.len() > 0))
}

/// What to say of the picture and frame generation before a start: "fsr"
/// (AMD's SDK is missing), "fgpic" (2X asked for with a picture without FSR).
pub fn picture_warnings(picture: &str, framegen: &str, sdk_missing: bool) -> Vec<&'static str> {
    match (picture_has_fsr(picture), framegen == "2") {
        (true, _) if sdk_missing => vec!["fsr"],
        (false, true) => vec!["fgpic"],
        _ => Vec::new(),
    }
}

/// Whether the start needs Microsoft's newer Direct3D 12: Windows 10 with a
/// shader model known to be below 6.6, and no runtime beside the program.
pub fn needs_d3d12(build: Option<u32>, model_66: Option<bool>, version: &Path) -> bool {
    build.is_some_and(|b| b < 22000) && model_66 == Some(false) && !version.join("D3D12").join("D3D12Core.dll").is_file()
}

/// Runs the version's own installer of AMD's SDK, without a window.
pub fn install_fsr(shell: &Path, script: &Path) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let out = std::process::Command::new(shell)
        .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "RemoteSigned", "-File"])
        .arg(script)
        .env("NO_COLOR", "1")
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(std::process::Stdio::null())
        .output()
        .map_err(|e| e.to_string())?;
    if out.status.success() {
        return Ok(());
    }
    let text = String::from_utf8_lossy(&out.stderr);
    let why = text.lines().map(str::trim).rfind(|l| !l.is_empty()).unwrap_or("the AMD SDK installer failed");
    Err(why.chars().take(300).collect())
}

fn sha256(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}

/// The runtime out of Microsoft's package, both checked.
fn runtime_from(package: &[u8]) -> Result<Vec<u8>, String> {
    if sha256(package) != D3D12_PACKAGE {
        return Err("Microsoft's package is not the expected one: nothing was installed".into());
    }
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(package)).map_err(|e| e.to_string())?;
    let entry = archive.by_name(D3D12_ENTRY).map_err(|e| e.to_string())?;
    let mut dll = Vec::new();
    entry.take(16 << 20).read_to_end(&mut dll).map_err(|e| e.to_string())?;
    if sha256(&dll) != D3D12_FILE {
        return Err("D3D12Core.dll is not the expected one: nothing was installed".into());
    }
    Ok(dll)
}

/// Downloads Microsoft's Direct3D 12 runtime into `version`'s `D3D12` folder.
pub async fn install_d3d12(client: reqwest::Client, version: PathBuf) -> Result<(), String> {
    let r = client.get(D3D12_URL).send().await.map_err(|e| e.to_string())?;
    if !r.status().is_success() {
        return Err(format!("NuGet answered {}", r.status()));
    }
    let package = r.bytes().await.map_err(|e| e.to_string())?;
    let dll = runtime_from(&package)?;
    let dir = version.join("D3D12");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let part = dir.join("D3D12Core.dll.part");
    std::fs::write(&part, dll).map_err(|e| e.to_string())?;
    std::fs::rename(&part, dir.join("D3D12Core.dll")).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("victory-providers-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn should_say_why_frame_generation_would_not_run() {
        assert_eq!(picture_warnings("series-s-fsr", "2", true), ["fsr"]);
        assert_eq!(picture_warnings("1080p-fsr", "0", true), ["fsr"]);
        assert!(picture_warnings("series-s-fsr", "2", false).is_empty());
        assert_eq!(picture_warnings("1080p-to-1440p", "2", false), ["fgpic"]);
        assert_eq!(picture_warnings("series-s", "2", true), ["fgpic"]);
        assert!(picture_warnings("native-1440p", "0", true).is_empty());
    }

    #[test]
    fn should_miss_the_sdk_until_every_library_is_there() {
        let dir = scratch("fsr");
        assert!(fsr_missing(&dir));
        for f in &FSR_FILES[..2] {
            std::fs::write(dir.join(f), b"x").unwrap();
        }
        assert!(fsr_missing(&dir));
        std::fs::write(dir.join(FSR_FILES[2]), b"").unwrap();
        assert!(fsr_missing(&dir), "an empty file is no library");
        std::fs::write(dir.join(FSR_FILES[2]), b"x").unwrap();
        assert!(!fsr_missing(&dir));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn should_offer_the_runtime_on_windows_10_below_shader_model_66_alone() {
        let dir = scratch("d3d12");
        assert!(needs_d3d12(Some(19045), Some(false), &dir));
        assert!(!needs_d3d12(Some(19045), Some(true), &dir));
        assert!(!needs_d3d12(Some(19045), None, &dir));
        assert!(!needs_d3d12(Some(26220), Some(false), &dir));
        std::fs::create_dir_all(dir.join("D3D12")).unwrap();
        std::fs::write(dir.join("D3D12").join("D3D12Core.dll"), b"x").unwrap();
        assert!(!needs_d3d12(Some(19045), Some(false), &dir));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn should_refuse_another_package() {
        assert!(runtime_from(b"not the package").is_err());
    }

    /// Downloads Microsoft's package (run with --ignored).
    #[test]
    #[ignore]
    fn installs_the_pinned_runtime() {
        let dir = scratch("real");
        tauri::async_runtime::block_on(install_d3d12(crate::client().unwrap(), dir.clone())).unwrap();
        let dll = std::fs::read(dir.join("D3D12").join("D3D12Core.dll")).unwrap();
        assert_eq!(sha256(&dll), D3D12_FILE);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
