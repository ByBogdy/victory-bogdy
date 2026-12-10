// SPDX-License-Identifier: GPL-3.0-or-later
//! The graphics card side of a start (launcher 1.4.0, engine V2.0 on):
//! - which vendor's adapter this PC has ([`detected_vendor`]), and which NVIDIA
//!   generation it is ([`nv_generation`]: DLSS Frame Generation needs RTX 40,
//!   multi-frame generation RTX 50);
//! - NVIDIA's DLSS / DLSS Frame Generation / Streamline files, fetched from
//!   NVIDIA's own GitHub release when the player asks (never shipped by the
//!   project): only the files listed in [`FILES`], each checked against its
//!   pinned size and SHA-256 before the folder is swapped in. As Androtim's
//!   MiniXS `get-dlss` does, only the needed entries of the 263 MiB archive are
//!   read, by HTTP ranges; a server without ranges gets the whole archive.
//! - the engine's own `nv-profile` (NVIDIA driver shader heap), elevated.

use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::{Path, PathBuf};

/// PCI vendor ids.
pub const VENDOR_AMD: u32 = 0x1002;
pub const VENDOR_NVIDIA: u32 = 0x10de;
/// Microsoft Basic Render Driver: never a choice.
pub const VENDOR_MICROSOFT: u32 = 0x1414;

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize)]
pub struct Adapter {
    pub name: String,
    pub vendor_id: u32,
    pub device_id: u32,
    /// Dedicated video memory in MiB (an integrated GPU has little or none).
    pub vram_mb: u64,
}

/// "AMD", "NVIDIA" or "" for a vendor id.
pub fn vendor_name(id: u32) -> &'static str {
    match id {
        VENDOR_AMD => "AMD",
        VENDOR_NVIDIA => "NVIDIA",
        _ => "",
    }
}

/// The vendor a start should prefer: the AMD or NVIDIA adapter with the most dedicated memory
/// (a discrete card over an integrated one on a hybrid laptop); "" when there is neither.
pub fn detected_vendor(adapters: &[Adapter]) -> &'static str {
    adapters
        .iter()
        .filter(|a| a.vendor_id != VENDOR_MICROSOFT && !vendor_name(a.vendor_id).is_empty())
        .max_by_key(|a| a.vram_mb)
        .map_or("", |a| vendor_name(a.vendor_id))
}

/// The vendors present, AMD first.
pub fn vendors_present(adapters: &[Adapter]) -> Vec<&'static str> {
    ["AMD", "NVIDIA"].into_iter().filter(|v| adapters.iter().any(|a| vendor_name(a.vendor_id) == *v)).collect()
}

/// The NVIDIA adapter a start on NVIDIA uses (most memory).
pub fn nvidia_adapter(adapters: &[Adapter]) -> Option<&Adapter> {
    adapters.iter().filter(|a| a.vendor_id == VENDOR_NVIDIA).max_by_key(|a| a.vram_mb)
}

/// An NVIDIA card's generation by its name: "rtx50" (Blackwell: DLSS multi-frame generation),
/// "rtx40" (Ada: DLSS Frame Generation 2x), "rtx30" / "rtx20" (DLSS upscaling, no DLSS Frame
/// Generation: FSR's runs there), "other" (GTX and older: no DLSS).
pub fn nv_generation(name: &str) -> &'static str {
    let n = name.to_ascii_uppercase();
    if n.contains("BLACKWELL") {
        return "rtx50";
    }
    if n.contains(" ADA") {
        return "rtx40";
    }
    if n.contains("QUADRO RTX") || n.contains("TITAN RTX") {
        return "rtx20";
    }
    let Some(at) = n.find("RTX ") else { return "other" };
    let model: String = n[at + 4..].chars().take_while(|c| c.is_ascii_alphanumeric()).collect();
    // RTX A2000-A6000: Ampere workstation cards.
    if model.starts_with('A') && model[1..].chars().all(|c| c.is_ascii_digit()) && model.len() > 1 {
        return "rtx30";
    }
    let digits: String = model.chars().take_while(char::is_ascii_digit).collect();
    if digits.len() != 4 {
        return "other";
    }
    match &digits[..2] {
        "50" => "rtx50",
        "40" => "rtx40",
        "30" => "rtx30",
        "20" => "rtx20",
        _ => "other",
    }
}

/// The values of the NVIDIA frame generation choice a card offers: "" leaves it to the game's F1
/// menu; DLSS Frame Generation from RTX 40, its multi-frame "mfg" on RTX 50; FSR's elsewhere.
pub fn nv_fg_choices(generation: &str) -> &'static [&'static str] {
    match generation {
        "rtx50" => &["", "off", "dlss", "mfg"],
        "rtx40" => &["", "off", "dlss"],
        _ => &["", "off", "fsr"],
    }
}

/// `KEY=value` pairs an NVIDIA frame generation choice adds to `VICTORY_LAUNCHER_SWITCHES`
/// (`FRAME_GENERATION` is the engine's F1 row: off, 2x, 3x, 4x; it needs DLSS or FSR upscaling).
/// `generator_key`: the start takes `FRAME_GENERATOR` too, so FSR's is asked for by name.
/// A choice the card does not offer adds nothing (the F1 menu decides).
pub fn nv_fg_switches(choice: &str, generation: &str, generator_key: bool) -> Vec<String> {
    if !nv_fg_choices(generation).contains(&choice) {
        return Vec::new();
    }
    match choice {
        "off" => vec!["FRAME_GENERATION=off".into()],
        "dlss" => vec!["FRAME_GENERATION=2x".into()],
        // Multi-frame generation: the most the RTX 50 series makes (4x).
        "mfg" => vec!["FRAME_GENERATION=4x".into()],
        "fsr" if generator_key => vec!["FRAME_GENERATION=2x".into(), "FRAME_GENERATOR=fsr".into()],
        "fsr" => vec!["FRAME_GENERATION=2x".into()],
        _ => Vec::new(),
    }
}

/// The third-party file of the RTX 20/30 frame generation unlock, which the player places
/// himself (the launcher never fetches or links it): `<engine>\mfg\winmm.dll`.
pub fn mfg_unlocker_file(version: &Path) -> PathBuf {
    version.join("mfg").join("winmm.dll")
}

// ---------------------------------------------------------------------------------------------
// DLSS files

/// NVIDIA Streamline, its official release on NVIDIA's GitHub (MIT licence; the DLSS libraries
/// inside are under the NVIDIA RTX SDKs licence).
pub const STREAMLINE_TAG: &str = "v2.14.16";
pub const STREAMLINE_URL: &str = "https://github.com/NVIDIA-RTX/Streamline/releases/download/v2.14.16/streamline-sdk-v2.14.16.zip";
pub const LICENSE_URL: &str = "https://github.com/NVIDIA-RTX/Streamline/blob/main/license.txt";
pub const DLSS_LICENSE_URL: &str = "https://github.com/NVIDIA/DLSS/blob/main/LICENSE.txt";

/// A file of the archive: its entry, the name it gets in the `dlss` folder, size and SHA-256.
pub struct Pinned {
    pub entry: &'static str,
    pub name: &'static str,
    pub size: u64,
    pub sha256: &'static str,
}

/// Every file taken, pinned from the v2.14.16 archive (release build, not `development/`);
/// each DLL is signed by NVIDIA Corporation.
pub const FILES: &[Pinned] = &[
    Pinned { entry: "bin/x64/nvngx_dlss.dll", name: "nvngx_dlss.dll", size: 58_956_912, sha256: "d00b5b0ab29c3ca101b70c3a5ecb3a01b7ef33766a3383a28a18623083e6123e" },
    Pinned { entry: "bin/x64/nvngx_dlssg.dll", name: "nvngx_dlssg.dll", size: 7_506_544, sha256: "8d59d49b36410dd6b62fef2503a5871d347415bd85d943fa0848563a95dd50c7" },
    Pinned { entry: "bin/x64/sl.interposer.dll", name: "sl.interposer.dll", size: 652_928, sha256: "b1d7395aebd7b9722841d64dcf7433680020b6a8e421f851c16d5ba0c2182edf" },
    Pinned { entry: "bin/x64/sl.common.dll", name: "sl.common.dll", size: 843_904, sha256: "38eea3b4209afc455636ea372b5933d65fcc13becec6c84d101dcfc4d8648f75" },
    Pinned { entry: "bin/x64/sl.dlss.dll", name: "sl.dlss.dll", size: 422_016, sha256: "18871eea87c90345da97d8109faa81ea7d5840e8d99b51b55b0e46cfa177f84e" },
    Pinned { entry: "bin/x64/sl.dlss_g.dll", name: "sl.dlss_g.dll", size: 637_056, sha256: "3ed9538df724993bea8a050195a6a78b9c8c8a566d5b05ade477aab3c390e90f" },
    Pinned { entry: "bin/x64/sl.reflex.dll", name: "sl.reflex.dll", size: 388_736, sha256: "443577e869352436ff7ec8f4d9c90418d3e95368436ce219261e0f4f07a38122" },
    Pinned { entry: "bin/x64/sl.pcl.dll", name: "sl.pcl.dll", size: 360_064, sha256: "5698c38e722318681f215c9fe68e45b9bedd51378acc699d8eee26e961e57770" },
    Pinned { entry: "bin/x64/nvngx_dlss.license.txt", name: "nvngx_dlss.license.txt", size: 26_727, sha256: "3027f23ca5a46dd9cb8183fbd522983a86f64d7daac5982912bf9f214671f294" },
    Pinned { entry: "license.txt", name: "streamline.license.txt", size: 1_591, sha256: "7b6f23e7d6f3ad6292f9308d2b42cdc3d82ae4e9b2abb55f230279d83bedd43d" },
];

/// The engine's DLSS model folder: `dlss` beside its program (PLAY_AMD.ps1's BOGDY_DLSS_PATH).
pub fn dlss_dir(version: &Path) -> PathBuf {
    version.join("dlss")
}

/// "ok" (every pinned file there at its size), "partial" (DLSS upscaling's library there, but not
/// all of them) or "missing". Sizes only: the full check is made when the files are fetched.
pub fn dlss_status(version: &Path) -> &'static str {
    let dir = dlss_dir(version);
    let fine = |p: &Pinned| std::fs::metadata(dir.join(p.name)).is_ok_and(|m| m.is_file() && m.len() == p.size);
    if FILES.iter().all(fine) {
        "ok"
    } else if FILES.iter().take(1).all(fine) {
        "partial"
    } else {
        "missing"
    }
}

fn sha256_hex(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}

/// Checks a file's bytes against its pin.
pub fn verify(p: &Pinned, bytes: &[u8]) -> Result<(), String> {
    if bytes.len() as u64 != p.size || sha256_hex(bytes) != p.sha256 {
        return Err(format!("{} is not NVIDIA's expected file (size or SHA-256): nothing was installed", p.name));
    }
    Ok(())
}

/// A file entry of a ZIP's central directory.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub name: String,
    pub method: u16,
    pub packed: u64,
    pub size: u64,
    pub header_at: u64,
}

fn u16_at(b: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(at..at + 2)?.try_into().ok()?))
}
fn u32_at(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?))
}

/// The central directory's size and offset, from the archive's last bytes (`tail`).
pub fn end_of_directory(tail: &[u8]) -> Option<(u64, u64)> {
    if tail.len() < 22 {
        return None;
    }
    let at = (0..=tail.len() - 22).rev().find(|&i| tail[i..i + 4] == [0x50, 0x4b, 5, 6])?;
    let size = u32_at(tail, at + 12)?;
    let offset = u32_at(tail, at + 16)?;
    // ZIP64 archives keep the real values elsewhere: not read here (the full download takes over).
    (offset != u32::MAX && size != u32::MAX).then_some((u64::from(size), u64::from(offset)))
}

/// The entries of a central directory.
pub fn directory_entries(dir: &[u8]) -> Vec<Entry> {
    let mut out = Vec::new();
    let mut at = 0usize;
    while u32_at(dir, at) == Some(0x0201_4b50) {
        let (Some(method), Some(packed), Some(size), Some(name_len), Some(extra), Some(note), Some(header_at)) = (
            u16_at(dir, at + 10),
            u32_at(dir, at + 20),
            u32_at(dir, at + 24),
            u16_at(dir, at + 28),
            u16_at(dir, at + 30),
            u16_at(dir, at + 32),
            u32_at(dir, at + 42),
        ) else {
            break;
        };
        let Some(name) = dir.get(at + 46..at + 46 + name_len as usize) else { break };
        out.push(Entry {
            name: String::from_utf8_lossy(name).replace('\\', "/"),
            method,
            packed: u64::from(packed),
            size: u64::from(size),
            header_at: u64::from(header_at),
        });
        at += 46 + name_len as usize + extra as usize + note as usize;
    }
    out
}

/// The file's bytes out of a piece of the archive that starts at its local header.
pub fn unpack(entry: &Entry, piece: &[u8]) -> Result<Vec<u8>, String> {
    if u32_at(piece, 0) != Some(0x0403_4b50) {
        return Err(format!("{}: no local header", entry.name));
    }
    let data_at = 30 + usize::from(u16_at(piece, 26).unwrap_or(0)) + usize::from(u16_at(piece, 28).unwrap_or(0));
    let data = piece.get(data_at..data_at + entry.packed as usize).ok_or_else(|| format!("{}: short piece", entry.name))?;
    let out = match entry.method {
        0 => data.to_vec(),
        8 => {
            let mut out = Vec::with_capacity(entry.size as usize);
            flate2::read::DeflateDecoder::new(data).take(entry.size + 1).read_to_end(&mut out).map_err(|e| e.to_string())?;
            out
        }
        m => return Err(format!("{}: compression {m} not supported", entry.name)),
    };
    if out.len() as u64 != entry.size {
        return Err(format!("{}: unexpected size", entry.name));
    }
    Ok(out)
}

/// The bytes past a local header's fixed part a piece fetches for its name and extra field.
const HEADER_ROOM: u64 = 30 + 1024;

/// A download address must stay on GitHub (its release files are served from githubusercontent.com).
fn github_host(url: &reqwest::Url) -> bool {
    url.scheme() == "https"
        && url.host_str().is_some_and(|h| h == "github.com" || h.ends_with(".githubusercontent.com"))
}

/// One HTTP range of the archive (`Range: bytes=...`); `Ok(None)` when the server sends the
/// whole file instead (no ranges), and the archive's full size from `Content-Range`.
async fn range(client: &reqwest::Client, spec: &str) -> Result<Option<(Vec<u8>, u64)>, String> {
    let r = client.get(STREAMLINE_URL).header(reqwest::header::RANGE, format!("bytes={spec}")).send().await.map_err(|e| e.to_string())?;
    if !github_host(r.url()) {
        return Err("unexpected download address".into());
    }
    if r.status() != reqwest::StatusCode::PARTIAL_CONTENT {
        // The whole file, or ranges refused: the full download takes over.
        let no_ranges = r.status().is_success() || matches!(r.status().as_u16(), 416 | 501);
        return if no_ranges { Ok(None) } else { Err(format!("NVIDIA's download answered {}", r.status())) };
    }
    let total = r
        .headers()
        .get(reqwest::header::CONTENT_RANGE)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.rsplit('/').next())
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    Ok(Some((r.bytes().await.map_err(|e| e.to_string())?.to_vec(), total)))
}

/// What a fetch reports as it goes: bytes read of those it needs.
pub type Report<'a> = &'a (dyn Fn(&'static str, u64, u64) + Send + Sync);

/// The pinned files by HTTP ranges; `Ok(None)` when the server does not take ranges.
async fn by_ranges(client: &reqwest::Client, report: Report<'_>) -> Result<Option<Vec<(usize, Vec<u8>)>>, String> {
    // GitHub's file server takes explicit ranges only (a suffix range answers 501): the size first.
    let head = client.head(STREAMLINE_URL).send().await.map_err(|e| e.to_string())?;
    if !github_host(head.url()) {
        return Err("unexpected download address".into());
    }
    let total = head
        .headers()
        .get(reqwest::header::CONTENT_LENGTH)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(0);
    if !head.status().is_success() || total < 22 {
        return Ok(None);
    }
    let Some((tail, _)) = range(client, &format!("{}-{}", total.saturating_sub(65536), total - 1)).await? else { return Ok(None) };
    if total < tail.len() as u64 {
        return Ok(None);
    }
    let Some((dir_size, dir_at)) = end_of_directory(&tail) else { return Ok(None) };
    let tail_at = total - tail.len() as u64;
    let dir = if dir_at >= tail_at && dir_at + dir_size <= total {
        tail[(dir_at - tail_at) as usize..(dir_at - tail_at + dir_size) as usize].to_vec()
    } else {
        let Some((d, _)) = range(client, &format!("{dir_at}-{}", dir_at + dir_size - 1)).await? else { return Ok(None) };
        d
    };
    let entries = directory_entries(&dir);
    let wanted: Vec<(usize, &Entry)> = FILES
        .iter()
        .enumerate()
        .map(|(i, p)| entries.iter().find(|e| e.name == p.entry).map(|e| (i, e)).ok_or_else(|| format!("NVIDIA's archive has no {}", p.entry)))
        .collect::<Result<_, _>>()?;
    let need: u64 = wanted.iter().map(|(_, e)| e.packed + HEADER_ROOM).sum();
    let mut done = 0u64;
    let mut out = Vec::new();
    for (i, e) in wanted {
        let end = (e.header_at + e.packed + HEADER_ROOM).min(total) - 1;
        let Some((piece, _)) = range(client, &format!("{}-{end}", e.header_at)).await? else { return Ok(None) };
        let bytes = unpack(e, &piece)?;
        verify(&FILES[i], &bytes)?;
        done += e.packed + HEADER_ROOM;
        report("download", done, need);
        out.push((i, bytes));
    }
    Ok(Some(out))
}

/// The pinned files out of the whole archive, downloaded into `scratch`.
async fn by_archive(client: &reqwest::Client, scratch: &Path, report: Report<'_>) -> Result<Vec<(usize, Vec<u8>)>, String> {
    use futures_util::StreamExt;
    use tokio::io::AsyncWriteExt;
    let r = client.get(STREAMLINE_URL).send().await.map_err(|e| e.to_string())?;
    if !github_host(r.url()) {
        return Err("unexpected download address".into());
    }
    if !r.status().is_success() {
        return Err(format!("NVIDIA's download answered {}", r.status()));
    }
    let total = r.content_length().unwrap_or(0);
    let path = scratch.join("streamline.zip.part");
    let mut file = tokio::fs::File::create(&path).await.map_err(|e| e.to_string())?;
    let mut done = 0u64;
    let mut stream = r.bytes_stream();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|e| e.to_string())?;
        file.write_all(&chunk).await.map_err(|e| e.to_string())?;
        done += chunk.len() as u64;
        report("download", done, total);
    }
    file.flush().await.map_err(|e| e.to_string())?;
    drop(file);
    let p = path.clone();
    let out = tauri::async_runtime::spawn_blocking(move || -> Result<Vec<(usize, Vec<u8>)>, String> {
        let mut archive = zip::ZipArchive::new(std::fs::File::open(&p).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
        let mut out = Vec::new();
        for (i, pin) in FILES.iter().enumerate() {
            let entry = archive.by_name(pin.entry).map_err(|_| format!("NVIDIA's archive has no {}", pin.entry))?;
            let mut bytes = Vec::new();
            entry.take(pin.size + 1).read_to_end(&mut bytes).map_err(|e| e.to_string())?;
            verify(pin, &bytes)?;
            out.push((i, bytes));
        }
        Ok(out)
    })
    .await
    .map_err(|e| e.to_string())?;
    let _ = std::fs::remove_file(&path);
    out
}

/// Removes a staging folder however the fetch returns.
struct Staging(PathBuf);
impl Drop for Staging {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Fetches NVIDIA's files into `<version>\dlss`: every file checked first, written into a staging
/// folder, then the folder swapped in by renames. Files of the old folder that are not NVIDIA's
/// pinned ones are carried over. `before_swap` is asked last (the game must not be running).
pub async fn install_dlss(client: reqwest::Client, version: PathBuf, report: Report<'_>, before_swap: &(dyn Fn() -> Result<(), String> + Send + Sync)) -> Result<(), String> {
    let staging = version.join("dlss.download");
    let _ = std::fs::remove_dir_all(&staging);
    std::fs::create_dir_all(&staging).map_err(|e| e.to_string())?;
    let _guard = Staging(staging.clone());
    let files = match by_ranges(&client, report).await? {
        Some(files) => files,
        None => by_archive(&client, &staging, report).await?,
    };
    report("install", 0, 1);
    for (i, bytes) in &files {
        std::fs::write(staging.join(FILES[*i].name), bytes).map_err(|e| e.to_string())?;
    }
    let dir = dlss_dir(&version);
    if dir.is_dir() {
        for e in std::fs::read_dir(&dir).map_err(|e| e.to_string())?.flatten() {
            let name = e.file_name();
            let ours = FILES.iter().any(|p| name.to_str().is_some_and(|n| n.eq_ignore_ascii_case(p.name)));
            if !ours && e.file_type().is_ok_and(|t| t.is_file()) {
                std::fs::copy(e.path(), staging.join(&name)).map_err(|e| e.to_string())?;
            }
        }
    }
    before_swap()?;
    swap_in(&staging, &dir)
}

/// Puts `staging` where `dir` is: the old folder renamed aside first, put back on a failure.
pub fn swap_in(staging: &Path, dir: &Path) -> Result<(), String> {
    let old = dir.with_extension("old");
    let _ = std::fs::remove_dir_all(&old);
    let had = dir.exists();
    if had {
        std::fs::rename(dir, &old).map_err(|e| format!("the dlss folder is in use: {e}"))?;
    }
    if let Err(e) = std::fs::rename(staging, dir) {
        if had {
            let _ = std::fs::rename(&old, dir);
        }
        return Err(e.to_string());
    }
    let _ = std::fs::remove_dir_all(&old);
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// nv-profile

/// Whether a version's program has the `nv-profile` command (NVIDIA driver shader heap): its
/// command list and its own message name it. Read from the file, never by running it.
pub fn exe_has_nv_profile(bytes: &[u8]) -> bool {
    let has = |needle: &[u8]| bytes.windows(needle.len()).any(|w| w == needle);
    has(b"nv-profile --remove") && has(b"shader heap")
}

/// [`exe_has_nv_profile`] of a program, remembered by its path, size and time.
pub fn nv_profile_supported(exe: &Path) -> bool {
    use std::sync::Mutex;
    static SEEN: Mutex<Option<(PathBuf, u64, std::time::SystemTime, bool)>> = Mutex::new(None);
    let Ok(meta) = std::fs::metadata(exe) else { return false };
    let (len, time) = (meta.len(), meta.modified().unwrap_or(std::time::UNIX_EPOCH));
    if let Ok(seen) = SEEN.lock() {
        if let Some((p, l, t, v)) = seen.as_ref() {
            if p == exe && *l == len && *t == time {
                return *v;
            }
        }
    }
    let v = std::fs::read(exe).is_ok_and(|b| exe_has_nv_profile(&b));
    if let Ok(mut seen) = SEEN.lock() {
        *seen = Some((exe.to_path_buf(), len, time, v));
    }
    v
}

/// The arguments of an `nv-profile` action: "install" (2048 MiB shader heap) or "remove".
pub fn nv_profile_args(action: &str) -> Option<&'static str> {
    match action {
        "install" => Some("nv-profile --mb 2048"),
        "remove" => Some("nv-profile --remove"),
        _ => None,
    }
}

/// Runs the program with those arguments as administrator (Windows asks the player), hidden,
/// and waits: `Err("cancelled")` when the player says no.
pub fn run_elevated(exe: &Path, args: &str) -> Result<(), String> {
    use windows::core::{HSTRING, PCWSTR};
    use windows::Win32::Foundation::{CloseHandle, ERROR_CANCELLED};
    use windows::Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject, INFINITE};
    use windows::Win32::UI::Shell::{ShellExecuteExW, SEE_MASK_NOCLOSEPROCESS, SEE_MASK_NO_CONSOLE, SHELLEXECUTEINFOW};
    use windows::Win32::UI::WindowsAndMessaging::SW_HIDE;
    let (verb, file, params) = (HSTRING::from("runas"), HSTRING::from(exe.as_os_str()), HSTRING::from(args));
    let dir = HSTRING::from(exe.parent().map(Path::as_os_str).unwrap_or_default());
    let mut info = SHELLEXECUTEINFOW {
        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NO_CONSOLE,
        lpVerb: PCWSTR(verb.as_ptr()),
        lpFile: PCWSTR(file.as_ptr()),
        lpParameters: PCWSTR(params.as_ptr()),
        lpDirectory: PCWSTR(dir.as_ptr()),
        nShow: SW_HIDE.0,
        ..Default::default()
    };
    // SAFETY: the structure and the strings it points at live through the call; the process
    // handle it returns is ours, waited on and closed here.
    unsafe {
        if let Err(e) = ShellExecuteExW(&mut info) {
            return Err(if e.code() == ERROR_CANCELLED.to_hresult() { "cancelled".into() } else { e.message() });
        }
        if info.hProcess.is_invalid() {
            return Err("the program did not start".into());
        }
        WaitForSingleObject(info.hProcess, INFINITE);
        let mut code = 1u32;
        let got = GetExitCodeProcess(info.hProcess, &mut code);
        let _ = CloseHandle(info.hProcess);
        got.map_err(|e| e.message())?;
        if code == 0 {
            Ok(())
        } else {
            Err(format!("nv-profile ended with code {code}"))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn a(name: &str, vendor_id: u32, vram_mb: u64) -> Adapter {
        Adapter { name: name.into(), vendor_id, device_id: 0, vram_mb }
    }

    #[test]
    fn should_prefer_the_discrete_card_and_ignore_microsofts() {
        assert_eq!(detected_vendor(&[a("Radeon Graphics", VENDOR_AMD, 512), a("GeForce RTX 4060 Laptop GPU", VENDOR_NVIDIA, 8188)]), "NVIDIA");
        assert_eq!(detected_vendor(&[a("Radeon RX 9060 XT", VENDOR_AMD, 16304), a("Microsoft Basic Render Driver", VENDOR_MICROSOFT, 0)]), "AMD");
        assert_eq!(detected_vendor(&[a("Microsoft Basic Render Driver", VENDOR_MICROSOFT, 0)]), "");
        assert_eq!(detected_vendor(&[a("Intel Arc A770", 0x8086, 16000)]), "");
        assert_eq!(vendors_present(&[a("x", VENDOR_NVIDIA, 1), a("y", VENDOR_AMD, 1)]), ["AMD", "NVIDIA"]);
    }

    #[test]
    fn should_tell_the_nvidia_generation_by_name() {
        assert_eq!(nv_generation("NVIDIA GeForce RTX 5090"), "rtx50");
        assert_eq!(nv_generation("NVIDIA GeForce RTX 5070 Ti Laptop GPU"), "rtx50");
        assert_eq!(nv_generation("NVIDIA RTX PRO 6000 Blackwell Workstation Edition"), "rtx50");
        assert_eq!(nv_generation("NVIDIA RTX 5000 Ada Generation"), "rtx40");
        assert_eq!(nv_generation("NVIDIA GeForce RTX 4060"), "rtx40");
        assert_eq!(nv_generation("NVIDIA GeForce RTX 3080"), "rtx30");
        assert_eq!(nv_generation("NVIDIA RTX A4000"), "rtx30");
        assert_eq!(nv_generation("NVIDIA GeForce RTX 2060 SUPER"), "rtx20");
        assert_eq!(nv_generation("Quadro RTX 5000"), "rtx20");
        assert_eq!(nv_generation("NVIDIA GeForce GTX 1660 Ti"), "other");
    }

    #[test]
    fn should_send_frame_generation_only_where_the_card_has_it() {
        assert!(nv_fg_switches("", "rtx50", true).is_empty());
        assert_eq!(nv_fg_switches("mfg", "rtx50", false), ["FRAME_GENERATION=4x"]);
        assert!(nv_fg_switches("mfg", "rtx40", false).is_empty(), "multi-frame is RTX 50 only");
        assert_eq!(nv_fg_switches("dlss", "rtx40", false), ["FRAME_GENERATION=2x"]);
        assert!(nv_fg_switches("dlss", "rtx30", false).is_empty(), "no DLSS Frame Generation before RTX 40");
        assert_eq!(nv_fg_switches("fsr", "rtx30", true), ["FRAME_GENERATION=2x", "FRAME_GENERATOR=fsr"]);
        assert_eq!(nv_fg_switches("fsr", "rtx20", false), ["FRAME_GENERATION=2x"]);
        assert_eq!(nv_fg_switches("off", "rtx30", false), ["FRAME_GENERATION=off"]);
        // Every value fits PLAY_AMD.ps1's check (^[A-Za-z0-9.]{1,8}$).
        for g in ["rtx50", "rtx40", "rtx30"] {
            for c in nv_fg_choices(g) {
                for kv in nv_fg_switches(c, g, true) {
                    let v = kv.split_once('=').unwrap().1;
                    assert!((1..=8).contains(&v.len()) && v.chars().all(|ch| ch.is_ascii_alphanumeric() || ch == '.'), "{kv}");
                }
            }
        }
    }

    #[test]
    fn should_pin_every_file_once() {
        for p in FILES {
            assert_eq!(p.sha256.len(), 64);
            assert!(p.sha256.chars().all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()));
            assert!(!p.entry.contains("development/"));
        }
        assert!(FILES.iter().any(|p| p.name == "nvngx_dlssg.dll"), "DLSS Frame Generation");
        assert!(STREAMLINE_URL.starts_with("https://github.com/NVIDIA-RTX/Streamline/releases/download/v2.14.16/"));
        assert!(verify(&FILES[0], b"not it").is_err());
    }

    /// A ZIP made here, read as the range reader reads it: tail, directory, each entry's piece.
    #[test]
    fn should_read_entries_from_pieces_of_the_archive() {
        use std::io::Write;
        let mut buf = std::io::Cursor::new(Vec::new());
        {
            let mut z = zip::ZipWriter::new(&mut buf);
            let deflate = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
            let stored = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
            z.start_file("bin/x64/a.dll", deflate).unwrap();
            z.write_all(&[7u8; 5000]).unwrap();
            z.start_file("license.txt", stored).unwrap();
            z.write_all(b"MIT").unwrap();
            z.finish().unwrap();
        }
        let zip = buf.into_inner();
        let (size, at) = end_of_directory(&zip[zip.len().saturating_sub(100)..]).unwrap();
        let entries = directory_entries(&zip[at as usize..(at + size) as usize]);
        assert_eq!(entries.iter().map(|e| e.name.as_str()).collect::<Vec<_>>(), ["bin/x64/a.dll", "license.txt"]);
        for (e, want) in entries.iter().zip([vec![7u8; 5000], b"MIT".to_vec()]) {
            let end = ((e.header_at + e.packed + HEADER_ROOM) as usize).min(zip.len());
            assert_eq!(unpack(e, &zip[e.header_at as usize..end]).unwrap(), want);
        }
        assert!(end_of_directory(b"short").is_none());
        assert!(unpack(&entries[0], b"PK\x01\x02 not a local header").is_err());
    }

    #[test]
    fn should_keep_downloads_on_github() {
        let u = |s: &str| reqwest::Url::parse(s).unwrap();
        assert!(github_host(&u("https://github.com/NVIDIA-RTX/Streamline")));
        assert!(github_host(&u("https://release-assets.githubusercontent.com/x")));
        assert!(!github_host(&u("https://evil.example/x")));
        assert!(!github_host(&u("https://githubusercontent.com.evil.example/x")));
        assert!(!github_host(&u("http://github.com/x")));
    }

    #[test]
    fn should_swap_the_folder_in_whole() {
        let root = std::env::temp_dir().join(format!("victory-dlss-swap-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (staging, dir) = (root.join("dlss.download"), root.join("dlss"));
        std::fs::create_dir_all(&staging).unwrap();
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("old.dll"), b"old").unwrap();
        std::fs::write(staging.join("nvngx_dlss.dll"), b"new").unwrap();
        swap_in(&staging, &dir).unwrap();
        assert!(dir.join("nvngx_dlss.dll").is_file() && !dir.join("old.dll").exists() && !staging.exists() && !root.join("dlss.old").exists());
        assert_eq!(dlss_status(&root), "missing", "sizes are not NVIDIA's");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn should_find_the_nv_profile_command_by_its_text() {
        assert!(exe_has_nv_profile(b"..zip-logsnv-profileexes.. `bogdy nv-profile --remove` takes it away.. shader heap set"));
        assert!(!exe_has_nv_profile(b"an older program"));
        assert_eq!(nv_profile_args("install"), Some("nv-profile --mb 2048"));
        assert_eq!(nv_profile_args("remove"), Some("nv-profile --remove"));
        assert_eq!(nv_profile_args("rm -rf"), None);
    }

    /// Downloads NVIDIA's files by ranges (run with --ignored; about 36 MB).
    #[test]
    #[ignore]
    fn fetches_the_pinned_files() {
        let root = std::env::temp_dir().join(format!("victory-dlss-real-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let most = std::sync::atomic::AtomicU64::new(0);
        let report = |_: &'static str, _: u64, total: u64| {
            most.fetch_max(total, std::sync::atomic::Ordering::Relaxed);
        };
        tauri::async_runtime::block_on(install_dlss(crate::client().unwrap(), root.clone(), &report, &|| Ok(()))).unwrap();
        assert_eq!(dlss_status(&root), "ok");
        // By ranges: about 36 MB of the 263 MiB archive.
        assert!(most.into_inner() < 50 << 20);
        let _ = std::fs::remove_dir_all(&root);
    }
}
