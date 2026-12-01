// SPDX-License-Identifier: GPL-3.0-or-later
//! PC FidelityFX upscaling on the existing ordered host-list bridge.
//! The API layouts and context approach follow DexNom/VIctory 4ad8692,
//! modules/fidelityfx.rs, and AMD FidelityFX SDK v2.4.0. Resource conversion
//! and frame-generation input ownership reuse the attributed NVIDIA bridge.
//! No guest upscaler dispatch is used while this provider is active.

use std::collections::HashMap;
use std::ffi::{CStr, c_void};
use std::path::Path;
use std::sync::{Mutex, OnceLock};
use windows::Win32::Graphics::Direct3D12::*;
use windows::core::Interface;

use super::{Library, Textures, Upscale, fsr::Resource};

#[repr(C)]
struct Header {
    kind: u64,
    next: *mut Header,
}
#[repr(C)]
struct Backend {
    header: Header,
    device: *mut c_void,
}
#[repr(C)]
struct Create {
    header: Header,
    flags: u32,
    render: [u32; 2],
    output: [u32; 2],
    message: usize,
}
#[repr(C)]
struct Dispatch {
    header: Header,
    list: *mut c_void,
    resources: [Resource; 7],
    jitter: [f32; 2],
    motion_scale: [f32; 2],
    render: [u32; 2],
    output: [u32; 2],
    sharpening: u8,
    sharpness: f32,
    frame_ms: f32,
    pre_exposure: f32,
    reset: u8,
    near: f32,
    far: f32,
    fov_y: f32,
    meters: f32,
    flags: u32,
}
#[repr(C)]
struct Provider {
    header: Header,
    id: u64,
    name: *const std::ffi::c_char,
}
type CreateFn = unsafe extern "C" fn(*mut *mut c_void, *mut Header, *const c_void) -> u32;
type DestroyFn = unsafe extern "C" fn(*mut *mut c_void, *const c_void) -> u32;
type Call = unsafe extern "C" fn(*mut *mut c_void, *mut Header) -> u32;
struct Api {
    _library: Library,
    create: CreateFn,
    destroy: DestroyFn,
    dispatch: Call,
    query: Call,
}
// SAFETY: loaded API entry points and the owned module handle are immutable.
unsafe impl Send for Api {}
// SAFETY: all context calls below are serialized by CONTEXTS.
unsafe impl Sync for Api {}
static API: OnceLock<Api> = OnceLock::new();
static CONTEXTS: Mutex<Option<HashMap<usize, Context>>> = Mutex::new(None);
struct Context {
    handle: usize,
    render: [u32; 2],
    output: [u32; 2],
    flags: u32,
    // Contexts replaced on a resize remain alive until the title destroys
    // its upscaler after draining GPU work. Never wait for that work from
    // inside the submitting thread or free an in-flight SDK allocation.
    retired: Vec<usize>,
}

fn header(kind: u64) -> Header {
    Header {
        kind,
        next: std::ptr::null_mut(),
    }
}
pub(super) fn ready() -> bool {
    API.get().is_some()
}

pub(super) fn init(dir: &Path) -> Result<(), String> {
    if ready() {
        return Ok(());
    }
    use windows_sys::Win32::System::LibraryLoader::{
        GetProcAddress, LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR, LOAD_LIBRARY_SEARCH_SYSTEM32,
        LoadLibraryExW,
    };
    let path = std::path::absolute(dir.join("amd_fidelityfx_upscaler_dx12.dll"))
        .map_err(|e| e.to_string())?;
    super::verify_signature(&path)?;
    let wide = super::wide(&path);
    // SAFETY: an absolute, signature-verified path; current-directory search is excluded.
    let module = unsafe {
        LoadLibraryExW(
            wide.as_ptr(),
            std::ptr::null_mut(),
            LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32,
        )
    };
    if module.is_null() {
        return Err(format!(
            "AMD PC upscaler did not load: {}",
            std::io::Error::last_os_error()
        ));
    }
    let library = Library(module);
    let get = |name: &CStr| {
        // SAFETY: the live AMD module and a NUL-terminated API symbol.
        unsafe { GetProcAddress(module, name.as_ptr().cast()) }
            .map(|f| f as *const c_void)
            .ok_or_else(|| format!("AMD PC upscaler is missing {}", name.to_string_lossy()))
    };
    // SAFETY: the SDK v2.4.0 exports use these C signatures.
    let api = unsafe {
        Api {
            create: std::mem::transmute::<*const c_void, CreateFn>(get(c"ffxCreateContext")?),
            destroy: std::mem::transmute::<*const c_void, DestroyFn>(get(c"ffxDestroyContext")?),
            dispatch: std::mem::transmute::<*const c_void, Call>(get(c"ffxDispatch")?),
            query: std::mem::transmute::<*const c_void, Call>(get(c"ffxQuery")?),
            _library: library,
        }
    };
    API.set(api)
        .map_err(|_| "AMD PC upscaler was initialized concurrently".to_string())?;
    tracing::info!("AMD PC FSR upscaler loaded; DLL signature verified; no DLSS dependency");
    Ok(())
}

fn valid_sizes(render: [u32; 2], output: [u32; 2]) -> bool {
    render
        .into_iter()
        .zip(output)
        .all(|(r, o)| r > 0 && o > 0 && r <= o && o <= 16384)
}

fn create(
    device: &ID3D12Device,
    render: [u32; 2],
    output: [u32; 2],
    flags: u32,
) -> Result<usize, String> {
    if !valid_sizes(render, output) {
        return Err("invalid PC FSR dimensions".into());
    }
    let api = API.get().ok_or("AMD PC FSR is not loaded")?;
    let mut backend = Backend {
        header: header(2),
        device: device.as_raw(),
    };
    let mut desc = Create {
        header: header(0x1_0000),
        flags,
        render,
        output,
        message: 0,
    };
    desc.header.next = &raw mut backend.header;
    let mut ctx = std::ptr::null_mut();
    // SAFETY: owned SDK descriptions and a live D3D12 device.
    let code = unsafe { (api.create)(&mut ctx, &raw mut desc.header, std::ptr::null()) };
    if code != 0 || ctx.is_null() {
        return Err(format!("AMD PC FSR context creation failed ({code})"));
    }
    let mut provider = Provider {
        header: header(6),
        id: 0,
        name: std::ptr::null(),
    };
    // SAFETY: the context just created and a provider-version output descriptor.
    let code = unsafe { (api.query)(&mut ctx, &raw mut provider.header) };
    if code != 0 {
        // SAFETY: creation succeeded; no commands have referenced this context.
        unsafe { (api.destroy)(&mut ctx, std::ptr::null()) };
        return Err(format!("AMD PC FSR provider query failed ({code})"));
    }
    let name = if provider.name.is_null() {
        "unknown".into()
    } else {
        // SAFETY: the SDK owns a NUL-terminated provider name.
        unsafe { CStr::from_ptr(provider.name) }.to_string_lossy()
    };
    tracing::info!(provider = %name, ?render, ?output, flags, "AMD PC FSR context created");
    Ok(ctx as usize)
}

/// Records into an ordered, open host list. The caller holds resources and
/// passes their current tracked states; the SDK restores these states.
pub(super) fn record(
    host: &crate::host::HostList,
    up: &Upscale,
    textures: &Textures,
) -> Result<(), String> {
    if !valid_sizes(up.camera.render, up.camera.output) {
        return Err("invalid PC FSR dispatch dimensions".into());
    }
    let api = API.get().ok_or("AMD PC FSR is not loaded")?;
    let mut resources = [Resource::NONE; 7];
    for (i, texture) in textures.iter().enumerate() {
        if let Some((texture, state)) = texture {
            // SAFETY: the external bridge retains a live texture on this host list.
            let d = unsafe { texture.GetDesc() };
            let needed = match i {
                6 => up.camera.output,
                2 => up.camera.motion_size(),
                3 => [1, 1],
                _ => up.camera.render,
            };
            if d.Width < u64::from(needed[0]) || d.Height < needed[1] {
                return Err(format!(
                    "PC FSR resource {i} does not cover the active rectangle"
                ));
            }
            resources[i] = Resource::texture(texture, *state);
            if !resources[i].supported() {
                return Err(format!(
                    "PC FSR resource {i} has an unsupported host format"
                ));
            }
        } else if [0, 1, 2, 6].contains(&i) {
            return Err(format!("PC FSR resource {i} is missing"));
        }
    }
    let mut contexts = CONTEXTS.lock().unwrap_or_else(|e| e.into_inner());
    let contexts = contexts.get_or_insert_with(HashMap::new);
    let old = contexts.get(&up.context);
    let changed = old.is_none_or(|c| {
        c.output != up.camera.output
            || c.flags != up.camera.flags
            || c.render
                .iter()
                .zip(up.camera.render)
                .any(|(&max, now)| now > max)
    });
    if changed {
        let device = crate::host::host().ok_or("no host device")?.device.clone();
        let handle = create(&device, up.camera.render, up.camera.output, up.camera.flags)?;
        let mut retired = Vec::new();
        if let Some(mut old) = contexts.remove(&up.context) {
            retired.append(&mut old.retired);
            retired.push(old.handle);
        }
        contexts.insert(
            up.context,
            Context {
                handle,
                render: up.camera.render,
                output: up.camera.output,
                flags: up.camera.flags,
                retired,
            },
        );
    }
    let ctx = contexts
        .get_mut(&up.context)
        .ok_or("PC FSR context missing")?;
    let mut handle = ctx.handle as *mut c_void;
    let sharpness = sharpness_for(up.sharpness);
    let mut dispatch = Dispatch {
        header: header(0x1_0001),
        list: host.list.as_raw(),
        resources,
        jitter: up.camera.jitter,
        motion_scale: up.camera.motion_scale,
        render: up.camera.render,
        output: up.camera.output,
        sharpening: u8::from(sharpness.is_some()),
        sharpness: sharpness.unwrap_or(0.0),
        frame_ms: up.frame_ms,
        pre_exposure: up.pre_exposure,
        reset: u8::from(changed || up.camera.reset),
        near: up.camera.near,
        far: up.camera.far,
        fov_y: up.camera.fov_y,
        meters: up.meters,
        flags: up.dispatch_flags,
    };
    // SAFETY: serialized context calls; live host textures and open ordered command list.
    let code = unsafe { (api.dispatch)(&mut handle, &raw mut dispatch.header) };
    if code != 0 {
        return Err(format!("AMD PC FSR dispatch failed ({code})"));
    }
    if changed {
        tracing::info!(
            render = ?up.camera.render,
            output = ?up.camera.output,
            title_sharpness = ?up.sharpness,
            sharpness = ?sharpness,
            amd_mip_bias = super::plan::fsr_mip_bias(up.camera.render, up.camera.output),
            "AMD PC FSR temporal upscaling recorded; frame-generation inputs retained separately (the title keeps its own sampler bias)"
        );
    }
    Ok(())
}

/// `VICTORY_FSR_SHARPNESS` unset (user-tested in beta16: sharper, no FPS lost).
const SHARPNESS_DEFAULT: f32 = 0.4;

/// What `VICTORY_FSR_SHARPNESS` asks of the upscaler's sharpening (RCAS):
/// [`SHARPNESS_DEFAULT`] unset or empty (beta16B default); `None` for `title`
/// (the title's own request); `Some(None)` for `off`/`0` (no sharpening);
/// `Some(Some(v))` for a value in (0, 1].
fn sharpness_asked(text: Option<&str>) -> Option<Option<f32>> {
    let text = text.unwrap_or("").trim().to_ascii_lowercase();
    match text.as_str() {
        "" => Some(Some(SHARPNESS_DEFAULT)),
        "title" | "default" => None,
        "off" | "no" => Some(None),
        _ => {
            let v = text.parse::<f32>().ok().filter(|v| v.is_finite())?;
            Some((v > 0.0).then_some(v.min(1.0)))
        }
    }
}

/// The sharpening the dispatch asks for: the title's (`title`), unless
/// `VICTORY_FSR_SHARPNESS=off|0..1` says another (unset: 0.4, the beta16B
/// default; a picture change). AMD's RCAS: 0 is the least and 1 the most sharpening; the
/// title's request is in the context-creation line. Whether the provider the
/// DLL picks (FSR 4 or FSR 3.1) applies it is the DLL's.
fn sharpness_for(title: Option<f32>) -> Option<f32> {
    static ASKED: OnceLock<Option<Option<f32>>> = OnceLock::new();
    let asked = *ASKED.get_or_init(|| {
        let text = std::env::var("VICTORY_FSR_SHARPNESS").ok();
        let asked = sharpness_asked(text.as_deref());
        if let Some(asked) = asked {
            tracing::info!(?asked, "AMD PC FSR sharpening set by VICTORY_FSR_SHARPNESS");
        }
        asked
    });
    asked.unwrap_or(title)
}

pub(super) fn destroy(context: usize) {
    let Some(api) = API.get() else { return };
    // Called on title context destruction, never from the submitting thread.
    crate::external::finish_submitted();
    let mut contexts = CONTEXTS.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(mut ctx) = contexts.as_mut().and_then(|c| c.remove(&context)) {
        ctx.retired.push(ctx.handle);
        for handle in ctx.retired {
            let mut handle = handle as *mut c_void;
            // SAFETY: the submission queue was drained before freeing SDK allocations.
            unsafe { (api.destroy)(&mut handle, std::ptr::null()) };
        }
    }
}

pub(super) fn probe() -> Result<(), String> {
    let host = crate::host::host().ok_or("no host GPU")?;
    let mut context = create(
        &host.device,
        [1280, 720],
        [1920, 1080],
        super::plan::FFX_DEPTH_INVERTED | super::plan::FFX_AUTO_EXPOSURE,
    )? as *mut c_void;
    let api = API.get().ok_or("AMD PC FSR is not loaded")?;
    // SAFETY: the probe recorded no GPU work.
    let code = unsafe { (api.destroy)(&mut context, std::ptr::null()) };
    if code != 0 {
        return Err(format!("PC FSR probe cleanup failed ({code})"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pc_fsr_layouts_match_sdk() {
        assert_eq!(size_of::<Create>(), 48);
        assert_eq!(size_of::<Dispatch>(), 432);
        assert_eq!(std::mem::offset_of!(Dispatch, resources), 24);
        assert_eq!(std::mem::offset_of!(Dispatch, frame_ms), 400);
        assert_eq!(std::mem::offset_of!(Dispatch, flags), 428);
    }
    #[test]
    fn fsr_sharpness_switch_reads_title_off_and_values() {
        // Unset (beta16B default): 0.4.
        assert_eq!(sharpness_asked(None), Some(Some(0.4)));
        assert_eq!(sharpness_asked(Some(" ")), Some(Some(0.4)));
        for title in [Some("title"), Some("DEFAULT"), Some("x")] {
            assert_eq!(sharpness_asked(title), None, "{title:?}");
        }
        assert_eq!(sharpness_asked(Some("off")), Some(None));
        assert_eq!(sharpness_asked(Some("0")), Some(None));
        assert_eq!(sharpness_asked(Some("-1")), Some(None));
        assert_eq!(sharpness_asked(Some(" 0.4 ")), Some(Some(0.4)));
        assert_eq!(sharpness_asked(Some("3")), Some(Some(1.0)));
        assert_eq!(sharpness_asked(Some("NaN")), None);
    }
    #[test]
    fn pc_fsr_refuses_empty_oversized_or_downscaled_outputs() {
        assert!(valid_sizes([1280, 720], [1920, 1080]));
        assert!(!valid_sizes([0, 720], [1920, 1080]));
        assert!(!valid_sizes([1920, 1080], [1280, 720]));
        assert!(!valid_sizes([1280, 720], [32768, 1080]));
    }
}
