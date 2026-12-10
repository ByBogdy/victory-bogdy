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


const V20_FSR_BASE: &str = "https://raw.githubusercontent.com/GPUOpen-LibrariesAndSDKs/FidelityFX-SDK/7539ae8b6568ad29ed78a753404351daf3b5cca7/Kits/FidelityFX/signedbin";
const V20_FSR_HASHES: [&str; 3] = [
    "e2191d3c0828be45eb8affd4e3ec0378f2293adc345b772a7170edcf3b021ecb",
    "aad4fccccb29084a655f9a4f9f613bd22c8c03fb4a0f8840148cc6543b4ccace",
    "e6843252f58b0341a0d80f6a20bc0d840643ee95bc48c22cac08745344577bb6",
];
const V20_D3D12_URL: &str = "https://www.nuget.org/api/v2/package/Microsoft.Direct3D.D3D12/1.620.2";
const V20_D3D12_PACKAGE: &str = "70489669c2bbeaf318b62d72b0ac3e753d521387bfc848c9763791c4e920bfcc";
const V20_D3D12_FILE: &str = "70a6d47d335b4a15180544c01a35b84474522a369dc582d85fe057313a3aeaa0";

fn file_present(path: &Path) -> bool {
    path.metadata().is_ok_and(|metadata| metadata.is_file() && metadata.len() > 0)
}

/// The published versions whose ZIP left AMD's FSR and Microsoft's D3D12Core out: the
/// launcher fetches the exact files those versions were tested with (pinned SHA-256).
pub fn runtime_repair_for(tag: &str) -> bool {
    tag == "v2.0.0"
}

/// Whether the launcher should fetch the runtime of `tag` before a start.
pub fn runtime_repair_needed(tag: &str, version: &Path) -> bool {
    runtime_repair_for(tag) && v20_runtime_missing(version)
}

pub fn v20_runtime_missing(version: &Path) -> bool {
    fsr_missing(&version.join("fsr")) || !file_present(&version.join("D3D12/D3D12Core.dll"))
}

async fn runtime_download(client: &reqwest::Client, url: &str, hash: &str) -> Result<Vec<u8>, String> {
    let mut response = client.get(url).timeout(std::time::Duration::from_secs(120))
        .send().await.and_then(reqwest::Response::error_for_status).map_err(|e| e.to_string())?;
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|e| e.to_string())? {
        if bytes.len() + chunk.len() > 128 * 1024 * 1024 {
            return Err("runtime download exceeds the size limit".into());
        }
        bytes.extend_from_slice(&chunk);
    }
    if sha256(&bytes) != hash {
        return Err("official runtime download failed SHA-256 verification".into());
    }
    Ok(bytes)
}

fn save_runtime(path: &Path, bytes: &[u8]) -> Result<(), String> {
    use std::io::Write;
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT_PART: AtomicU64 = AtomicU64::new(0);
    let sequence = NEXT_PART.fetch_add(1, Ordering::Relaxed);
    let part = path.with_extension(format!("dll.{}.{sequence}.part", std::process::id()));
    std::fs::create_dir_all(path.parent().ok_or("runtime path has no parent")?).map_err(|e| e.to_string())?;
    let mut file = std::fs::OpenOptions::new().create_new(true).write(true).open(&part).map_err(|e| e.to_string())?;
    let result = file.write_all(bytes);
    drop(file);
    let result = result.and_then(|_| {
        if file_present(path) {
            Ok(())
        } else {
            std::fs::rename(&part, path)
        }
    });
    let _ = std::fs::remove_file(part);
    result.map_err(|e| e.to_string())
}

/// Repair the official V2.0 ZIP, which ships without the AMD and Microsoft runtimes.
pub async fn install_v20_runtime(client: &reqwest::Client, version: &Path) -> Result<(), String> {
    let fsr = version.join("fsr");
    for (name, hash) in FSR_FILES.into_iter().zip(V20_FSR_HASHES) {
        let path = fsr.join(name);
        if !file_present(&path) {
            let url = format!("{V20_FSR_BASE}/{name}");
            let bytes = runtime_download(client, &url, hash).await.map_err(|e| format!("{name}: {e}"))?;
            save_runtime(&path, &bytes)?;
        }
    }
    let core = version.join("D3D12/D3D12Core.dll");
    if !file_present(&core) {
        let package = runtime_download(client, V20_D3D12_URL, V20_D3D12_PACKAGE).await?;
        let dll = runtime_from(&package, V20_D3D12_PACKAGE, V20_D3D12_FILE)?;
        save_runtime(&core, &dll)?;
    }
    Ok(())
}

/// The runtime out of Microsoft's package, both checked.
fn runtime_from(package: &[u8], package_hash: &str, file_hash: &str) -> Result<Vec<u8>, String> {
    if sha256(package) != package_hash {
        return Err("Microsoft's package is not the expected one: nothing was installed".into());
    }
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(package)).map_err(|e| e.to_string())?;
    let entry = archive.by_name(D3D12_ENTRY).map_err(|e| e.to_string())?;
    let mut dll = Vec::new();
    entry.take(16 << 20).read_to_end(&mut dll).map_err(|e| e.to_string())?;
    if sha256(&dll) != file_hash {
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
    let dll = runtime_from(&package, D3D12_PACKAGE, D3D12_FILE)?;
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
    fn should_repair_only_v200_when_its_runtime_is_missing() {
        let dir = std::env::temp_dir().join(format!("victory-rt-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("fsr")).unwrap();
        assert!(runtime_repair_needed("v2.0.0", &dir));
        assert!(!runtime_repair_needed("v1.8.0", &dir), "other versions keep their own packaging");
        for f in FSR_FILES {
            std::fs::write(dir.join("fsr").join(f), b"x").unwrap();
        }
        assert!(runtime_repair_needed("v2.0.0", &dir), "D3D12Core still missing");
        save_runtime(&dir.join("D3D12/D3D12Core.dll"), b"y").unwrap();
        assert!(!runtime_repair_needed("v2.0.0", &dir));
        // A second save over a present file keeps it and leaves no part file behind.
        save_runtime(&dir.join("D3D12/D3D12Core.dll"), b"z").unwrap();
        assert_eq!(std::fs::read(dir.join("D3D12/D3D12Core.dll")).unwrap(), b"y");
        assert_eq!(std::fs::read_dir(dir.join("D3D12")).unwrap().count(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Downloads V2.0's four runtime files from AMD and Microsoft into an empty folder (run with --ignored).
    #[test]
    #[ignore]
    fn should_fetch_and_verify_the_v20_runtime() {
        let dir = std::env::temp_dir().join(format!("victory-rt-net-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        assert!(runtime_repair_needed("v2.0.0", &dir));
        let client = reqwest::Client::builder().https_only(true).build().unwrap();
        tauri::async_runtime::block_on(install_v20_runtime(&client, &dir)).unwrap();
        assert!(!runtime_repair_needed("v2.0.0", &dir));
        for (name, hash) in FSR_FILES.into_iter().zip(V20_FSR_HASHES) {
            assert_eq!(sha256(&std::fs::read(dir.join("fsr").join(name)).unwrap()), hash);
        }
        assert_eq!(sha256(&std::fs::read(dir.join("D3D12/D3D12Core.dll")).unwrap()), V20_D3D12_FILE);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn should_refuse_another_package() {
        assert!(runtime_from(b"not the package", D3D12_PACKAGE, D3D12_FILE).is_err());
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
