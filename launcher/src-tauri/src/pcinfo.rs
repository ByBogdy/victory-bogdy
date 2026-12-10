// SPDX-License-Identifier: GPL-3.0-or-later
//! Reads the PC's facts for "Analyse my PC" with Windows' own APIs: DXGI for the
//! graphics card (name, dedicated VRAM, driver version), a D3D12 feature check
//! for Resizable BAR / Smart Access Memory (GPU upload heaps), the display mode,
//! the memory status, the CPU from the registry, the Windows settings for
//! hardware-accelerated GPU scheduling and Game Mode, and free disk space.
//! Read-only; nothing is stored beyond the launcher's own folder, nothing is sent.

use crate::advice::PcInfo;
use windows::core::{Interface, HSTRING, PCWSTR};
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::Graphics::Direct3D::D3D_FEATURE_LEVEL_12_0;
use windows::Win32::Graphics::Direct3D12::{
    D3D12CreateDevice, ID3D12Device, D3D12_FEATURE_D3D12_OPTIONS16, D3D12_FEATURE_D3D12_OPTIONS7, D3D12_FEATURE_DATA_D3D12_OPTIONS16,
    D3D12_FEATURE_DATA_D3D12_OPTIONS7, D3D12_FEATURE_DATA_SHADER_MODEL, D3D12_FEATURE_SHADER_MODEL, D3D12_MESH_SHADER_TIER_NOT_SUPPORTED,
    D3D_SHADER_MODEL_6_0, D3D_SHADER_MODEL_6_6,
};
use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, IDXGIAdapter1, IDXGIDevice, IDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE};
use windows::Win32::Graphics::Gdi::{EnumDisplaySettingsW, DEVMODEW, ENUM_CURRENT_SETTINGS};
use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
use windows::Win32::System::Registry::{RegGetValueW, HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_REG_DWORD, RRF_RT_REG_SZ};
use windows::Win32::System::SystemInformation::{
    GetLogicalProcessorInformation, GlobalMemoryStatusEx, RelationProcessorCore, MEMORYSTATUSEX, SYSTEM_LOGICAL_PROCESSOR_INFORMATION,
};

pub(crate) fn reg_string(key: HKEY, sub: &str, value: &str) -> Option<String> {
    let (sub, value) = (HSTRING::from(sub), HSTRING::from(value));
    let mut buf = [0u16; 512];
    let mut size = (buf.len() * 2) as u32;
    // SAFETY: the buffer and its size in bytes are ours and live through the call.
    let r = unsafe { RegGetValueW(key, &sub, &value, RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr().cast()), Some(&mut size)) };
    if r != ERROR_SUCCESS {
        return None;
    }
    let len = (size as usize / 2).min(buf.len());
    let text = String::from_utf16_lossy(&buf[..len]);
    Some(text.trim_end_matches('\0').trim().to_string())
}

fn reg_dword(key: HKEY, sub: &str, value: &str) -> Option<u32> {
    let (sub, value) = (HSTRING::from(sub), HSTRING::from(value));
    let mut v = 0u32;
    let mut size = 4u32;
    // SAFETY: a u32 and its size in bytes, ours for the call.
    let r = unsafe { RegGetValueW(key, &sub, &value, RRF_RT_REG_DWORD, None, Some((&mut v as *mut u32).cast()), Some(&mut size)) };
    (r == ERROR_SUCCESS).then_some(v)
}

/// Whether a Windows service (or driver) of that name is registered.
pub fn service_present(name: &str) -> bool {
    name.chars().all(|c| c.is_ascii_alphanumeric()) && reg_dword(HKEY_LOCAL_MACHINE, &format!(r"SYSTEM\CurrentControlSet\Services\{name}"), "Start").is_some()
}

/// Physical cores and logical processors.
fn cores_threads() -> (u32, u32) {
    let threads = std::thread::available_parallelism().map_or(0, |n| n.get() as u32);
    let mut len = 0u32;
    // SAFETY: the first call only asks for the size.
    let _ = unsafe { GetLogicalProcessorInformation(None, &mut len) };
    let item = std::mem::size_of::<SYSTEM_LOGICAL_PROCESSOR_INFORMATION>() as u32;
    if len == 0 || item == 0 {
        return (0, threads);
    }
    let mut items = vec![SYSTEM_LOGICAL_PROCESSOR_INFORMATION::default(); (len / item) as usize + 1];
    // SAFETY: `items` holds at least `len` bytes.
    if unsafe { GetLogicalProcessorInformation(Some(items.as_mut_ptr()), &mut len) }.is_err() {
        return (0, threads);
    }
    let used = (len / item) as usize;
    let cores = items[..used.min(items.len())].iter().filter(|i| i.Relationship == RelationProcessorCore).count() as u32;
    (cores, threads)
}

/// Windows' build number (22000 and up is Windows 11).
pub fn windows_build() -> Option<u32> {
    reg_string(HKEY_LOCAL_MACHINE, r"SOFTWARE\Microsoft\Windows NT\CurrentVersion", "CurrentBuild")?.parse().ok()
}

/// Whether the default adapter runs shader model 6.6 with Windows' own Direct3D 12;
/// `None` without an answer. A runtime that does not know 6.6 refuses the question.
pub fn shader_model_66() -> Option<bool> {
    // SAFETY: plain COM calls with owned results; the structure is ours for the call.
    unsafe {
        let factory: IDXGIFactory1 = CreateDXGIFactory1().ok()?;
        let adapter = factory.EnumAdapters1(0).ok()?;
        let mut device: Option<ID3D12Device> = None;
        D3D12CreateDevice(&adapter, D3D_FEATURE_LEVEL_12_0, &mut device).ok()?;
        let device = device?;
        let ask = |model| {
            let mut m = D3D12_FEATURE_DATA_SHADER_MODEL { HighestShaderModel: model };
            device
                .CheckFeatureSupport(D3D12_FEATURE_SHADER_MODEL, (&mut m as *mut D3D12_FEATURE_DATA_SHADER_MODEL).cast(), std::mem::size_of_val(&m) as u32)
                .ok()
                .map(|()| m.HighestShaderModel.0)
        };
        match ask(D3D_SHADER_MODEL_6_6) {
            Some(m) => Some(m >= D3D_SHADER_MODEL_6_6.0),
            None => ask(D3D_SHADER_MODEL_6_0).map(|_| false),
        }
    }
}

/// The graphics card a start would use (the hardware adapter with the most VRAM), for the check before
/// PLAY: its name, PCI vendor, and whether Direct3D 12 says it runs mesh shaders (`None`: no answer).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GpuSupport {
    pub name: String,
    pub vendor: u32,
    pub mesh_shaders: Option<bool>,
}

pub fn gpu_support() -> Option<GpuSupport> {
    // SAFETY: plain COM calls on interfaces we own; the description and the feature structure are ours.
    unsafe {
        let factory = CreateDXGIFactory1::<IDXGIFactory1>().ok()?;
        let mut best: Option<(IDXGIAdapter1, u64)> = None;
        let mut i = 0;
        while let Ok(adapter) = factory.EnumAdapters1(i) {
            i += 1;
            let Ok(desc) = adapter.GetDesc1() else { continue };
            if desc.Flags & (DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32) != 0 {
                continue;
            }
            let vram = desc.DedicatedVideoMemory as u64;
            if best.as_ref().is_none_or(|(_, v)| vram > *v) {
                best = Some((adapter, vram));
            }
        }
        let (adapter, _) = best?;
        let desc = adapter.GetDesc1().ok()?;
        let end = desc.Description.iter().position(|&c| c == 0).unwrap_or(desc.Description.len());
        let mut out = GpuSupport { name: String::from_utf16_lossy(&desc.Description[..end]).trim().to_string(), vendor: desc.VendorId, mesh_shaders: None };
        let mut device: Option<ID3D12Device> = None;
        if D3D12CreateDevice(&adapter, D3D_FEATURE_LEVEL_12_0, &mut device).is_ok() {
            if let Some(device) = device {
                let mut o = D3D12_FEATURE_DATA_D3D12_OPTIONS7::default();
                if device
                    .CheckFeatureSupport(D3D12_FEATURE_D3D12_OPTIONS7, (&mut o as *mut D3D12_FEATURE_DATA_D3D12_OPTIONS7).cast(), std::mem::size_of_val(&o) as u32)
                    .is_ok()
                {
                    out.mesh_shaders = Some(o.MeshShaderTier != D3D12_MESH_SHADER_TIER_NOT_SUPPORTED);
                }
            }
        }
        Some(out)
    }
}

/// Every hardware adapter (Windows' software one and Microsoft's Basic Render Driver left out),
/// for the Play page's AMD / NVIDIA choice.
pub fn adapters() -> Vec<crate::nvidia::Adapter> {
    let mut out = Vec::new();
    // SAFETY: plain COM calls on interfaces we own; descriptions are copied out.
    unsafe {
        let Ok(factory) = CreateDXGIFactory1::<IDXGIFactory1>() else { return out };
        let mut i = 0;
        while let Ok(adapter) = factory.EnumAdapters1(i) {
            i += 1;
            let Ok(desc) = adapter.GetDesc1() else { continue };
            if desc.Flags & (DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32) != 0 || desc.VendorId == crate::nvidia::VENDOR_MICROSOFT {
                continue;
            }
            let end = desc.Description.iter().position(|&c| c == 0).unwrap_or(desc.Description.len());
            let a = crate::nvidia::Adapter {
                name: String::from_utf16_lossy(&desc.Description[..end]).trim().to_string(),
                vendor_id: desc.VendorId,
                device_id: desc.DeviceId,
                vram_mb: (desc.DedicatedVideoMemory as u64) >> 20,
            };
            // One card can be listed once per output: keep it once.
            if !out.iter().any(|o: &crate::nvidia::Adapter| o.vendor_id == a.vendor_id && o.device_id == a.device_id && o.name == a.name) {
                out.push(a);
            }
        }
    }
    out
}

/// The first hardware adapter: name, vendor, dedicated VRAM (MiB), driver version, Resizable BAR.
fn graphics(info: &mut PcInfo) {
    // SAFETY: plain COM calls on interfaces we own; descriptions are copied out.
    unsafe {
        let Ok(factory) = CreateDXGIFactory1::<IDXGIFactory1>() else { return };
        let mut best: Option<(IDXGIAdapter1, u64)> = None;
        let mut i = 0;
        while let Ok(adapter) = factory.EnumAdapters1(i) {
            i += 1;
            let Ok(desc) = adapter.GetDesc1() else { continue };
            if desc.Flags & (DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32) != 0 {
                continue;
            }
            let vram = desc.DedicatedVideoMemory as u64;
            if best.as_ref().is_none_or(|(_, v)| vram > *v) {
                best = Some((adapter, vram));
            }
        }
        let Some((adapter, vram)) = best else { return };
        if let Ok(desc) = adapter.GetDesc1() {
            let end = desc.Description.iter().position(|&c| c == 0).unwrap_or(desc.Description.len());
            info.gpu = String::from_utf16_lossy(&desc.Description[..end]).trim().to_string();
            info.gpu_vendor = desc.VendorId;
        }
        info.vram_mb = vram >> 20;
        if let Ok(v) = adapter.CheckInterfaceSupport(&IDXGIDevice::IID) {
            let v = v as u64;
            info.driver = format!("{}.{}.{}.{}", v >> 48, (v >> 32) & 0xffff, (v >> 16) & 0xffff, v & 0xffff);
        }
        // GPU upload heaps need the CPU to see all of the VRAM: Resizable BAR / SAM on.
        let mut device: Option<ID3D12Device> = None;
        if D3D12CreateDevice(&adapter, D3D_FEATURE_LEVEL_12_0, &mut device).is_ok() {
            if let Some(device) = device {
                let mut o = D3D12_FEATURE_DATA_D3D12_OPTIONS16::default();
                if device
                    .CheckFeatureSupport(D3D12_FEATURE_D3D12_OPTIONS16, (&mut o as *mut D3D12_FEATURE_DATA_D3D12_OPTIONS16).cast(), std::mem::size_of_val(&o) as u32)
                    .is_ok()
                {
                    info.rebar = Some(o.GPUUploadHeapSupported.as_bool());
                }
            }
        }
    }
}

fn display(info: &mut PcInfo) {
    let mut mode = DEVMODEW { dmSize: std::mem::size_of::<DEVMODEW>() as u16, ..Default::default() };
    // SAFETY: the primary display's current mode into our structure.
    if unsafe { EnumDisplaySettingsW(PCWSTR::null(), ENUM_CURRENT_SETTINGS, &mut mode) }.as_bool() {
        info.width = mode.dmPelsWidth;
        info.height = mode.dmPelsHeight;
        info.refresh = mode.dmDisplayFrequency;
    }
}

/// The memory a start can count on now, in MiB: physical memory that is free, and how much
/// more the system lets a program commit (RAM and page file together, less what is committed).
pub fn memory_now() -> Option<(u64, u64)> {
    let mut mem = MEMORYSTATUSEX { dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    // SAFETY: our structure with its length set.
    unsafe { GlobalMemoryStatusEx(&mut mem) }.ok()?;
    Some((mem.ullAvailPhys >> 20, mem.ullAvailPageFile >> 20))
}

/// Whether a graphics card with a driver of its own answers (DXGI alone, no device is made):
/// `Some(false)` when Windows offers only its software adapter; `None` without an answer.
pub fn driver_present() -> Option<bool> {
    // SAFETY: plain COM calls on interfaces we own; the description is read in place.
    unsafe {
        let factory: IDXGIFactory1 = CreateDXGIFactory1().ok()?;
        let mut i = 0;
        while let Ok(adapter) = factory.EnumAdapters1(i) {
            i += 1;
            let Ok(desc) = adapter.GetDesc1() else { continue };
            if desc.Flags & (DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32) == 0 && adapter.CheckInterfaceSupport(&IDXGIDevice::IID).is_ok() {
                return Some(true);
            }
        }
        Some(false)
    }
}

pub fn free_gb(path: &std::path::Path) -> Option<u64> {
    let p = HSTRING::from(path.as_os_str());
    let mut free = 0u64;
    // SAFETY: a path string and an out value, ours for the call.
    unsafe { GetDiskFreeSpaceExW(&p, Some(&mut free), None, None) }.ok()?;
    Some(free >> 30)
}

pub fn read() -> PcInfo {
    let (cores, threads) = cores_threads();
    let mut info = PcInfo {
        cpu: reg_string(HKEY_LOCAL_MACHINE, r"HARDWARE\DESCRIPTION\System\CentralProcessor\0", "ProcessorNameString").unwrap_or_default(),
        cores,
        threads,
        ..Default::default()
    };
    graphics(&mut info);
    display(&mut info);
    let mut mem = MEMORYSTATUSEX { dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    // SAFETY: our structure with its length set.
    if unsafe { GlobalMemoryStatusEx(&mut mem) }.is_ok() {
        info.ram_mb = mem.ullTotalPhys >> 20;
    }
    // Hardware-accelerated GPU scheduling: HwSchMode 2 on, 1 off (absent: the driver's default, unknown).
    info.hags = reg_dword(HKEY_LOCAL_MACHINE, r"SYSTEM\CurrentControlSet\Control\GraphicsDrivers", "HwSchMode").map(|v| v == 2);
    // Game Mode is on unless the player turned it off.
    info.game_mode = Some(reg_dword(HKEY_CURRENT_USER, r"Software\Microsoft\GameBar", "AutoGameModeEnabled").is_none_or(|v| v != 0));
    info.free_disk_gb = crate::local_app_data().ok().and_then(|p| free_gb(&p));
    let nt = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";
    info.windows_build = match (reg_string(HKEY_LOCAL_MACHINE, nt, "CurrentBuild"), reg_dword(HKEY_LOCAL_MACHINE, nt, "UBR")) {
        (Some(b), Some(u)) => format!("{b}.{u}"),
        (Some(b), None) => b,
        _ => String::new(),
    };
    info
}

#[cfg(test)]
mod tests {
    /// Reads this PC (run with --ignored): every API answers without failing.
    #[test]
    #[ignore]
    fn reads_this_pc() {
        let (free, commit) = super::memory_now().expect("the memory status");
        assert!(free > 0 && commit > 0);
        assert_eq!(super::driver_present(), Some(true));
        let pc = super::read();
        println!("{pc:#?}");
        assert!(pc.threads > 0 && pc.ram_mb > 0);
        println!("build {:?}, shader model 6.6 {:?}", super::windows_build(), super::shader_model_66());
    }
}