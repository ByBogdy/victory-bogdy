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
/// `ffxQueryDescGetVersions` (FidelityFX API, SDK 2.4.0): the versions the
/// DLL offers a device for one kind of context.
#[repr(C)]
struct GetVersions {
    header: Header,
    create_kind: u64,
    device: *mut c_void,
    count: *mut u64,
    ids: *mut u64,
    names: *mut *const std::ffi::c_char,
}
/// `ffxOverrideVersion`: the version a context is made with.
#[repr(C)]
struct OverrideVersion {
    header: Header,
    id: u64,
}
const CREATE_UPSCALE: u64 = 0x1_0000;
const GET_VERSIONS: u64 = 4;
const OVERRIDE_VERSION: u64 = 5;

/// The upscaler version asked for (`VICTORY_FSR_VERSION`, the F1 menu's
/// "FSR VERSION"; beta.22). Other forks measured FSR 3.1.6 about 7 % faster
/// than 4.1.2 on cards without FSR 4's matrix units (RX 6700 XT 25.1 against
/// 23.4 fps, xmem PR #526; RX 7900 XTX 31.7 against 28.3, ReVictory-RDNA3),
/// with a softer picture. The idea and the API's version query follow
/// ReVIctory f9049a5 and Vesper 2b3afab6 (both GPL); written here anew.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Wanted {
    /// The DLL's own choice (4.1.2 where it offers it): as before beta.22.
    Auto,
    /// The newest FSR 3.1.x offered, even beside 4.
    Fsr3_1,
    /// FSR 4.1.x where offered, otherwise the newest 3.1.
    Fsr4,
}

fn wanted_of(set: Option<&str>) -> Wanted {
    match set.map(|v| v.trim().to_ascii_lowercase()).as_deref() {
        Some("3" | "3.1") => Wanted::Fsr3_1,
        Some("4" | "4.1") => Wanted::Fsr4,
        _ => Wanted::Auto,
    }
}

/// A version name as a number list: `"FSR 3.1.6"`, `"v4.1.2"` → `[3, 1, 6]`
/// / `[4, 1, 2]`; anything after the numbers (`" (ML)"`, `"*"`) is left out.
fn version_parts(name: &str) -> Vec<u32> {
    let name = name.trim();
    let name = name
        .get(..3)
        .filter(|head| head.eq_ignore_ascii_case("fsr"))
        .map_or(name, |_| name[3..].trim_start());
    let name = name.strip_prefix(['v', 'V']).unwrap_or(name);
    let end = name
        .find(|c: char| !(c.is_ascii_digit() || c == '.'))
        .unwrap_or(name.len());
    name[..end]
        .split('.')
        .map_while(|part| part.parse().ok())
        .collect()
}

/// Of the versions offered, the one `wanted` names: its place, or none
/// (the DLL's own choice stands).
fn choose(offered: &[(u64, String)], wanted: Wanted) -> Option<usize> {
    let newest = |major: u32, minor: u32| {
        offered
            .iter()
            .enumerate()
            .map(|(at, (_, name))| (at, version_parts(name)))
            .filter(|(_, parts)| parts.len() >= 2 && parts[0] == major && parts[1] == minor)
            .max_by(|(_, a), (_, b)| a.cmp(b))
            .map(|(at, _)| at)
    };
    match wanted {
        Wanted::Auto => None,
        Wanted::Fsr3_1 => newest(3, 1),
        Wanted::Fsr4 => newest(4, 1).or_else(|| newest(3, 1)),
    }
}

/// The version id to make upscaler contexts with, asked of the DLL once
/// (none: its own choice).
fn override_id(api: &Api, device: &ID3D12Device) -> Option<u64> {
    static CHOSEN: OnceLock<Option<u64>> = OnceLock::new();
    *CHOSEN.get_or_init(|| {
        let wanted = wanted_of(std::env::var("VICTORY_FSR_VERSION").ok().as_deref());
        if wanted == Wanted::Auto {
            return None;
        }
        let offered = offered(api, device);
        tracing::info!(
            ?wanted,
            offered = ?offered.iter().map(|(_, name)| name.as_str()).collect::<Vec<_>>(),
            "AMD PC FSR: upscaler versions the DLL offers this card"
        );
        let Some(at) = choose(&offered, wanted) else {
            tracing::warn!(
                ?wanted,
                "AMD PC FSR: the version asked for is not offered; the DLL's own choice is used"
            );
            return None;
        };
        Some(offered[at].0)
    })
}

/// The upscaler versions the DLL offers `device`: id and name.
fn offered(api: &Api, device: &ID3D12Device) -> Vec<(u64, String)> {
    let mut count = 0u64;
    let mut query = GetVersions {
        header: header(GET_VERSIONS),
        create_kind: CREATE_UPSCALE,
        device: device.as_raw(),
        count: &mut count,
        ids: std::ptr::null_mut(),
        names: std::ptr::null_mut(),
    };
    // SAFETY: a version query (no context) naming a live device; first the count.
    let code = unsafe { (api.query)(std::ptr::null_mut(), &raw mut query.header) };
    if code != 0 || count == 0 {
        return Vec::new();
    }
    let mut ids = vec![0u64; count as usize];
    let mut names = vec![std::ptr::null::<std::ffi::c_char>(); count as usize];
    query.ids = ids.as_mut_ptr();
    query.names = names.as_mut_ptr();
    // SAFETY: as above, with room for `count` ids and names.
    let code = unsafe { (api.query)(std::ptr::null_mut(), &raw mut query.header) };
    if code != 0 {
        return Vec::new();
    }
    let filled = (count as usize).min(ids.len());
    ids.into_iter()
        .zip(names)
        .take(filled)
        .filter(|(_, name)| !name.is_null())
        // SAFETY: NUL-terminated names the DLL owns.
        .map(|(id, name)| {
            (
                id,
                unsafe { CStr::from_ptr(name) }
                    .to_string_lossy()
                    .into_owned(),
            )
        })
        .collect()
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

/// The provider the last upscaler context made runs, as FidelityFX names it
/// (`ffxQueryGetProviderVersion`: "4.1.2", "3.1.5", with a trailing `*` when
/// it is the driver's): for the start's notice and the F3 panel.
static PROVIDER: Mutex<Option<String>> = Mutex::new(None);

/// That name; none before the first context (the start's probe makes one).
pub(super) fn provider() -> Option<String> {
    PROVIDER.lock().unwrap_or_else(|e| e.into_inner()).clone()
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
    // The version asked for (`VICTORY_FSR_VERSION`), after the backend.
    let mut version = override_id(api, device).map(|id| OverrideVersion {
        header: header(OVERRIDE_VERSION),
        id,
    });
    if let Some(version) = version.as_mut() {
        backend.header.next = &raw mut version.header;
    }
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
    if !provider.name.is_null() {
        *PROVIDER.lock().unwrap_or_else(|e| e.into_inner()) = Some(name.into_owned());
    }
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

    fn offered(names: &[&str]) -> Vec<(u64, String)> {
        names
            .iter()
            .enumerate()
            .map(|(id, name)| (id as u64, (*name).to_string()))
            .collect()
    }

    #[test]
    fn should_read_the_fsr_version_setting() {
        assert_eq!(wanted_of(None), Wanted::Auto);
        assert_eq!(wanted_of(Some("")), Wanted::Auto);
        assert_eq!(wanted_of(Some("auto")), Wanted::Auto);
        assert_eq!(wanted_of(Some("3.1")), Wanted::Fsr3_1);
        assert_eq!(wanted_of(Some(" 3 ")), Wanted::Fsr3_1);
        assert_eq!(wanted_of(Some("4")), Wanted::Fsr4);
        assert_eq!(wanted_of(Some("9")), Wanted::Auto);
    }

    #[test]
    fn should_read_version_names_as_numbers() {
        assert_eq!(version_parts("FSR 3.1.6"), vec![3, 1, 6]);
        assert_eq!(version_parts("v4.1.2 (ML)"), vec![4, 1, 2]);
        assert_eq!(version_parts("4.1.2*"), vec![4, 1, 2]);
        assert_eq!(version_parts("3.1.10"), vec![3, 1, 10]);
    }

    #[test]
    fn should_choose_the_newest_3_1_even_beside_4() {
        let all = offered(&["2.3.4", "3.1.5", "4.1.2", "3.1.6"]);
        assert_eq!(choose(&all, Wanted::Fsr3_1), Some(3));
        assert_eq!(
            choose(&offered(&["3.1.9", "3.1.10"]), Wanted::Fsr3_1),
            Some(1)
        );
        assert_eq!(choose(&offered(&["4.1.2", "2.3.4"]), Wanted::Fsr3_1), None);
    }

    #[test]
    fn should_choose_4_where_offered_else_the_newest_3_1() {
        assert_eq!(choose(&offered(&["3.1.6", "4.1.2"]), Wanted::Fsr4), Some(1));
        assert_eq!(choose(&offered(&["3.1.5", "3.1.6"]), Wanted::Fsr4), Some(1));
        assert_eq!(choose(&offered(&["4.0.3", "2.3.4"]), Wanted::Fsr4), None);
    }

    #[test]
    fn should_leave_the_dlls_choice_on_auto() {
        assert_eq!(choose(&offered(&["3.1.6", "4.1.2"]), Wanted::Auto), None);
    }

    #[test]
    fn version_query_layouts_match_sdk() {
        assert_eq!(size_of::<GetVersions>(), 56);
        assert_eq!(size_of::<OverrideVersion>(), 24);
    }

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
