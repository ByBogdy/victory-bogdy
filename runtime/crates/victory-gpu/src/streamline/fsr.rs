//! AMD FSR 3 frame generation (the FidelityFX API's frame generation and its
//! frame interpolation swap chain), for cards DLSS Frame Generation does not
//! run on. Off by default; loaded at run time from a folder of the user's.
//!
//! - `VICTORY_FSR_FRAMEGEN=1`: our swap chain is FidelityFX's frame
//!   interpolation swap chain, and every present is told the depth and motion
//!   vectors of the last upscaling submitted before it (the same inputs DLSS
//!   Frame Generation is given), so that one frame is generated between each
//!   two the title renders. With `VICTORY_FRAMEGEN=1` as well, DLSS Frame
//!   Generation is used where it runs, this where it does not; never both.
//! - `VICTORY_FIDELITYFX_DIR`: the folder of `amd_fidelityfx_loader_dx12.dll`
//!   and `amd_fidelityfx_framegeneration_dx12.dll` (AMD's signed DLLs of the
//!   FidelityFX SDK's `bin`; default: a `fidelityfx` folder beside our exe).
//! - `VICTORY_FSR_PACING` (`hybrid,fence` when unset; `spin`: FidelityFX's
//!   defaults): how the FSR 3.x swap chain's presenter waits ([`pacing`]).
//! - `VICTORY_FSR_PROVIDER` (`auto`, `newest`; unset: the FSR 3.x one with
//!   the PC upscaler, as before): the frame interpolation swap chain's
//!   provider ([`swap_chain_provider_asked`]). The one running is logged.
//! - `VICTORY_FSR_PRESENT_STATS` (1 by default, 2, 0): the presentation
//!   cadence line ([`Cadence`]).
//!
//! Anything missing (the folder, a signature, the swap chain) leaves our plain
//! present as it was, with a warning in the log. Like DLSS Frame Generation,
//! it needs the line of submissions (`VICTORY_THIN=1` or
//! `VICTORY_ASYNC_SUBMIT=1`), and the title's upscaling has to run (its own
//! FidelityFX at the Series S sizes, or DLSS).

use std::ffi::{CStr, c_void};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::*};
use std::sync::{Mutex, OnceLock};

use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::core::Interface;

use super::{Library, plan};

const LOADER: &str = "amd_fidelityfx_loader_dx12.dll";
const FRAMEGEN: &str = "amd_fidelityfx_framegeneration_dx12.dll";

// Structure types (ffx_api.h, ffx_framegeneration.h, ffx_api_dx12.h,
// ffx_api_framegeneration_dx12.h of FidelityFX SDK 2.x).
const CREATE_BACKEND_DX12: u64 = 0x0000_0002;
const CREATE_FRAMEGENERATION: u64 = 0x0002_0001;
const CONFIGURE_FRAMEGENERATION: u64 = 0x0002_0002;
const DISPATCH_PREPARE_V2: u64 = 0x0002_000c;
const CREATE_FRAMEGENERATION_VERSION: u64 = 0x0002_000e;
/// `ffxCreateContextDescFrameGenerationHudless` (a header and one format, laid
/// out as [`Version`]).
const CREATE_FRAMEGENERATION_HUDLESS: u64 = 0x0002_0009;
const CREATE_SWAPCHAIN_FOR_HWND_DX12: u64 = 0x0003_0006;
const CREATE_SWAPCHAIN_VERSION_DX12: u64 = 0x0003_000b;
const DISPATCH_WAIT_FOR_PRESENTS_DX12: u64 = 0x0003_0007;
/// The versions our structures are those of.
const FRAMEGENERATION_VERSION: u32 = (4 << 22) | 2;
const SWAPCHAIN_VERSION: u32 = 4 << 22;

// Frame generation context creation flags.
const FG_DISPLAY_RESOLUTION_MV: u32 = 1 << 1;
const FG_MV_JITTER_CANCELLATION: u32 = 1 << 2;
const FG_DEPTH_INVERTED: u32 = 1 << 3;
const FG_DEPTH_INFINITE: u32 = 1 << 4;
const FG_HIGH_DYNAMIC_RANGE: u32 = 1 << 5;
/// Dispatch flag: draws the tear and pacing lines (`VICTORY_FSR_FRAMEGEN_DEBUG=1`).
const FG_DRAW_DEBUG_TEAR_LINES: u32 = 1 << 0;
const FG_DRAW_DEBUG_PACING_LINES: u32 = 1 << 4;

// Resource states and types.
const STATE_COMMON: u32 = 1 << 0;
const STATE_UNORDERED_ACCESS: u32 = 1 << 1;
const STATE_COMPUTE_READ: u32 = 1 << 2;
const STATE_PIXEL_READ: u32 = 1 << 3;
const STATE_COPY_SRC: u32 = 1 << 4;
const STATE_COPY_DEST: u32 = 1 << 5;
const STATE_RENDER_TARGET: u32 = 1 << 8;
const STATE_DEPTH_ATTACHMENT: u32 = 1 << 9;
const TYPE_TEXTURE2D: u32 = 2;
const USAGE_UAV: u32 = 1 << 1;
const USAGE_DEPTHTARGET: u32 = 1 << 2;
const USAGE_STENCILTARGET: u32 = 1 << 5;

const OK: u32 = 0;

#[repr(C)]
struct Header {
    kind: u64,
    next: *mut Header,
}

impl Header {
    fn new(kind: u64) -> Self {
        Header {
            kind,
            next: std::ptr::null_mut(),
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Dims {
    width: u32,
    height: u32,
}

impl From<[u32; 2]> for Dims {
    fn from([width, height]: [u32; 2]) -> Self {
        Dims { width, height }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Floats {
    x: f32,
    y: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Rect {
    left: i32,
    top: i32,
    width: i32,
    height: i32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct ResourceDescription {
    kind: u32,
    format: u32,
    width: u32,
    height: u32,
    depth: u32,
    mip_count: u32,
    flags: u32,
    usage: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub(super) struct Resource {
    resource: *mut c_void,
    description: ResourceDescription,
    state: u32,
}

impl Resource {
    pub(super) const NONE: Resource = Resource {
        resource: std::ptr::null_mut(),
        description: ResourceDescription {
            kind: 0,
            format: 0,
            width: 0,
            height: 0,
            depth: 0,
            mip_count: 0,
            flags: 0,
            usage: 0,
        },
        state: STATE_COMMON,
    };

    /// `ffxApiGetResourceDX12` of a 2D texture in D3D12 state `state`.
    pub(super) fn texture(texture: &ID3D12Resource, state: u32) -> Resource {
        // SAFETY: a live resource.
        let desc = unsafe { texture.GetDesc() };
        let usage = match desc.Format {
            DXGI_FORMAT_D16_UNORM | DXGI_FORMAT_D32_FLOAT => USAGE_DEPTHTARGET,
            DXGI_FORMAT_D24_UNORM_S8_UINT | DXGI_FORMAT_D32_FLOAT_S8X24_UINT => {
                USAGE_DEPTHTARGET | USAGE_STENCILTARGET
            }
            _ => 0,
        } | if desc
            .Flags
            .contains(D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS)
        {
            USAGE_UAV
        } else {
            0
        };
        Resource {
            resource: texture.as_raw(),
            description: ResourceDescription {
                kind: TYPE_TEXTURE2D,
                format: surface_format(desc.Format),
                width: desc.Width as u32,
                height: desc.Height,
                depth: u32::from(desc.DepthOrArraySize),
                mip_count: u32::from(desc.MipLevels),
                flags: 0,
                usage,
            },
            state: ffx_state(state),
        }
    }

    pub(super) fn supported(&self) -> bool {
        self.description.kind == TYPE_TEXTURE2D && self.description.format != 0
    }
}

#[repr(C)]
struct CreateSwapChainForHwnd {
    header: Header,
    swap_chain: *mut *mut c_void,
    hwnd: HWND,
    desc: *const DXGI_SWAP_CHAIN_DESC1,
    fullscreen: *const c_void,
    factory: *mut c_void,
    queue: *mut c_void,
}

#[repr(C)]
struct Version {
    header: Header,
    version: u32,
}

#[repr(C)]
struct CreateFrameGeneration {
    header: Header,
    flags: u32,
    display_size: Dims,
    max_render_size: Dims,
    back_buffer_format: u32,
}

#[repr(C)]
struct CreateBackend {
    header: Header,
    device: *mut c_void,
}

type FrameGenerationCallback = unsafe extern "C" fn(params: *mut Header, user: *mut c_void) -> u32;

#[repr(C)]
struct ConfigureFrameGeneration {
    header: Header,
    swap_chain: *mut c_void,
    present_callback: *const c_void,
    present_callback_user: *mut c_void,
    frame_generation_callback: Option<FrameGenerationCallback>,
    frame_generation_callback_user: *mut c_void,
    frame_generation_enabled: bool,
    allow_async_workloads: bool,
    hudless_color: Resource,
    flags: u32,
    only_present_generated: bool,
    generation_rect: Rect,
    frame_id: u64,
}

/// SDK 2.4.0 ffxDispatchDescFrameGeneration. Count callback work, never
/// infer displayed/generated FPS from an enabled configuration bit.
#[repr(C)]
struct GenerateDescription {
    header: Header,
    command_list: *mut c_void,
    present_color: Resource,
    outputs: [Resource; 4],
    requested_frames: u32,
    reset: bool,
    transfer_function: u32,
    luminance: [f32; 2],
    generation_rect: Rect,
    frame_id: u64,
}

struct GenerationTelemetry([AtomicU64; 6]);
impl GenerationTelemetry {
    const fn new() -> Self {
        Self([const { AtomicU64::new(0) }; 6])
    }
    fn record(&self, code: u32, requested: u32, reset: bool, micros: u64) {
        self.0[0].fetch_add(1, Relaxed);
        if code == OK {
            self.0[1].fetch_add(1, Relaxed);
            self.0[2].fetch_add(u64::from(requested), Relaxed);
        } else {
            self.0[4].fetch_add(1, Relaxed);
        }
        self.0[3].fetch_add(u64::from(reset), Relaxed);
        self.0[5].fetch_add(micros, Relaxed);
    }
    fn take(&self) -> [u64; 6] {
        std::array::from_fn(|i| self.0[i].swap(0, Relaxed))
    }
}
static GENERATION: GenerationTelemetry = GenerationTelemetry::new();

#[repr(C)]
struct PrepareV2 {
    header: Header,
    frame_id: u64,
    flags: u32,
    command_list: *mut c_void,
    render_size: Dims,
    jitter_offset: Floats,
    motion_vector_scale: Floats,
    frame_time_delta: f32,
    reset: bool,
    camera_near: f32,
    camera_far: f32,
    camera_fov_angle_vertical: f32,
    view_space_to_meters_factor: f32,
    depth: Resource,
    motion_vectors: Resource,
    camera_position: [f32; 3],
    camera_up: [f32; 3],
    camera_right: [f32; 3],
    camera_forward: [f32; 3],
}

type Context = *mut c_void;
type Create =
    unsafe extern "C" fn(context: *mut Context, desc: *mut Header, memory: *const c_void) -> u32;
type Destroy = unsafe extern "C" fn(context: *mut Context, memory: *const c_void) -> u32;
type Configure = unsafe extern "C" fn(context: *mut Context, desc: *const Header) -> u32;
type Dispatch = unsafe extern "C" fn(context: *mut Context, desc: *const Header) -> u32;
type Query = unsafe extern "C" fn(context: *mut Context, desc: *mut Header) -> u32;

#[repr(C)]
struct Providers {
    header: Header,
    effect: u64,
    device: *mut c_void,
    count: *mut u64,
    ids: *mut u64,
    names: *mut *const std::ffi::c_char,
}
#[repr(C)]
struct OverrideProvider {
    header: Header,
    id: u64,
}

// Analytical provider selection follows eikkapine/victory-amd def4380,
// framegen.rs (GPL-3.0). The ML provider needs a real world-space camera,
// which this bridge does not yet capture; never supply an invented pose.
fn analytical_provider(query: Query, effect: u64) -> Result<u64, String> {
    for (id, name) in providers(query, effect, std::ptr::null_mut())? {
        if name.starts_with("3.") {
            tracing::info!(provider = %name, effect, "AMD FSR analytical provider selected; ML camera path disabled");
            if effect == CREATE_FRAMEGENERATION {
                // What the generation context will be asked of, until one is made and says.
                note_generation_provider(&name);
            }
            return Ok(id);
        }
    }
    Err("AMD SDK has no analytical FSR 3 provider; ML frame generation requires verified world-camera inputs".into())
}

/// The ML generator (4.x) FidelityFX offers for the device, if any
/// (`VICTORY_FG_ML=1`, [`crate::fg_camera`]).
fn ml_provider(query: Query, device: *mut c_void) -> Option<u64> {
    let list = providers(query, CREATE_FRAMEGENERATION, device).ok()?;
    let (id, name) = newest(&list).filter(|(_, name)| name.starts_with("4."))?;
    tracing::info!(provider = %name, "AMD FSR ML frame generation asked for, with the title's camera");
    Some(*id)
}

/// The providers (version id, name) FidelityFX has for an effect
/// (`ffxQueryDescGetVersions`), in its order; `device` (may be null) lets
/// the query reach providers that come with the driver.
fn providers(query: Query, effect: u64, device: *mut c_void) -> Result<Vec<(u64, String)>, String> {
    let mut count = 0u64;
    let mut desc = Providers {
        header: Header::new(4),
        effect,
        device,
        count: &mut count,
        ids: std::ptr::null_mut(),
        names: std::ptr::null_mut(),
    };
    // SAFETY: an SDK provider-count query with owned output storage.
    let code = unsafe { query(std::ptr::null_mut(), &raw mut desc.header) };
    if code != OK || count == 0 || count > 64 {
        return Err(format!(
            "FSR provider query failed ({code}, {count} providers)"
        ));
    }
    let capacity = count as usize;
    let mut ids = vec![0; capacity];
    let mut names = vec![std::ptr::null(); capacity];
    desc.ids = ids.as_mut_ptr();
    desc.names = names.as_mut_ptr();
    // SAFETY: arrays sized by the bounded SDK count.
    let code = unsafe { query(std::ptr::null_mut(), &raw mut desc.header) };
    if code != OK || count as usize > capacity {
        return Err("FSR provider inventory changed during query".into());
    }
    Ok(ids
        .into_iter()
        .zip(names)
        .take(count as usize)
        .filter(|(_, name)| !name.is_null())
        // SAFETY: NUL-terminated names owned by the signed SDK, copied at
        // once (the SDK may reuse their memory on a later query).
        .map(|(id, name)| {
            (
                id,
                unsafe { CStr::from_ptr(name) }
                    .to_string_lossy()
                    .into_owned(),
            )
        })
        .collect())
}

/// `ffxQueryGetProviderVersion` (ffx_api.h): which provider a context runs.
const QUERY_GET_PROVIDER_VERSION: u64 = 6;

#[repr(C)]
struct ProviderVersion {
    header: Header,
    id: u64,
    name: *const std::ffi::c_char,
}

/// The provider a live context runs (version id, name), if FidelityFX says.
fn provider_of(query: Query, context: &mut Context) -> Option<(u64, String)> {
    let mut desc = ProviderVersion {
        header: Header::new(QUERY_GET_PROVIDER_VERSION),
        id: 0,
        name: std::ptr::null(),
    };
    // SAFETY: a live context and a description that lives through the call.
    let code = unsafe { query(context, &raw mut desc.header) };
    (code == OK && !desc.name.is_null()).then(|| {
        // SAFETY: a NUL-terminated name owned by the SDK, copied at once.
        (
            desc.id,
            unsafe { CStr::from_ptr(desc.name) }
                .to_string_lossy()
                .into_owned(),
        )
    })
}

/// Which swap chain provider is asked for (`VICTORY_FSR_PROVIDER`).
#[derive(Clone, Copy, Debug, PartialEq)]
enum SwapChainProvider {
    /// Before beta15: the analytical FSR 3.x one whenever the PC upscaler is
    /// ready (`3`, `analytical`).
    Analytical,
    /// No override: FidelityFX picks (unset, empty or `auto`; the default
    /// since beta15: on the RX 9060 XT presents late by more than two
    /// refreshes fell from ~25 % to ~8 %, 2k draws 19.6 -> 20.8 FPS).
    Auto,
    /// The highest version FidelityFX lists (`newest`).
    Newest,
}

/// `VICTORY_FSR_PROVIDER`: `auto` or `newest` let the frame interpolation
/// swap chain be another provider than the FSR 3.x one we force with the PC
/// upscaler (`auto` is the default since beta15); `3` or `analytical`:
/// the FSR 3.x one, as before beta15.
///
/// GPUOpen's manual (FSR SDK 2.4, "Frame interpolation swap chain"): the
/// 4.0.0 swap chain ("AMD FSR Frame Generation (Swapchain)", RX 9000 or
/// later) has Driver-Assisted Frame Pacing with Adrenalin 26.10.1 or later,
/// in exclusive fullscreen or a borderless window covering the display,
/// VSync off and presents inside the VRR window, falling back to its own
/// pacing otherwise; "the AMD FSR API selects between them automatically",
/// and 3.1.7's pacing "may not be optimal" below 30 frames a second in.
/// Forcing the 3.x provider rules the 4.0.0 one out. Only the swap chain
/// is affected: the frame generation context stays the analytical 3.x one
/// (the ML one needs a world camera we do not capture). The manual does not
/// say a 3.1.x generation context and a 4.x swap chain go together; the
/// beta15 A/B ran it without trouble; if FidelityFX does not make the swap chain, it is made again
/// with the 3.x provider.
fn swap_chain_provider_asked(value: Option<&str>) -> SwapChainProvider {
    match value.map(|v| v.trim().to_ascii_lowercase()).as_deref() {
        Some("auto") => SwapChainProvider::Auto,
        Some("newest" | "latest") => SwapChainProvider::Newest,
        Some("3" | "analytical") => SwapChainProvider::Analytical,
        _ => SwapChainProvider::Auto,
    }
}

/// A provider name's version (`4.0.0`, `3.1.7`...), for [`newest`].
fn version_of(name: &str) -> Option<(u32, u32, u32)> {
    let mut parts = name
        .split(|c: char| !c.is_ascii_digit())
        .filter(|p| !p.is_empty())
        .map(|p| p.parse::<u32>().ok());
    Some((
        parts.next()??,
        parts.next().flatten().unwrap_or(0),
        parts.next().flatten().unwrap_or(0),
    ))
}

/// The provider with the highest version (the first of equals).
fn newest(list: &[(u64, String)]) -> Option<&(u64, String)> {
    list.iter()
        .filter_map(|p| version_of(&p.1).map(|v| (v, p)))
        .fold(
            None,
            |best: Option<((u32, u32, u32), &(u64, String))>, (v, p)| match best {
                Some((b, _)) if b >= v => best,
                _ => Some((v, p)),
            },
        )
        .map(|(_, p)| p)
}

/// The loader's exports.
struct Ffx {
    _framegen: Library,
    _loader: Library,
    create: Create,
    destroy: Destroy,
    configure: Configure,
    dispatch: Dispatch,
    analytical: Option<(u64, u64)>,
    /// `ffxQuery`, for the provider lists and versions.
    query: Option<Query>,
}

static FFX: OnceLock<Ffx> = OnceLock::new();
/// Our swap chain is FidelityFX's frame interpolation swap chain.
static SWAP_CHAIN: AtomicBool = AtomicBool::new(false);
/// Frame generation ran on the last present.
static ON: AtomicBool = AtomicBool::new(false);
/// The last present wanted generated frames: asked on, the line of
/// submissions up and not held off by `VICTORY_FG_MIN_FPS`
/// ([`generation_wanted`]).
static WANTED: AtomicBool = AtomicBool::new(false);
// Since the last frame-rate line: presents with frame generation on, off,
// and prepare dispatches that failed.
static PRESENTS_ON: AtomicU64 = AtomicU64::new(0);
static PRESENTS_OFF: AtomicU64 = AtomicU64::new(0);
static FAILED: AtomicU64 = AtomicU64::new(0);
/// Presents with frame generation on given the colour without the interface.
static HUDLESS_GIVEN: AtomicU64 = AtomicU64::new(0);

// From trustno1-coder/VIctory-NVIDIA PR #2746 (4d32a155): frame generation's
// history starts again while a menu's full-screen blur is drawn.
/// The frame a pixel program of the title's full-screen blur last drew in,
/// plus one (0: never). See [`screen_blur_recent`].
static SCREEN_BLUR_FRAME: AtomicU64 = AtomicU64::new(0);
/// Frames whose frame generation was told to start its history again for it.
static BLUR_RESETS: AtomicU64 = AtomicU64::new(0);

/// Whether a pixel program is the title's full-screen blur, by its name in
/// the container: `PS_GaussianAberrativePrePass`, which the weapon wheel
/// (and menus like it) draws the world behind it with, together with its
/// down- and upsample copies and `PS_LateComposite`.
pub(crate) fn is_screen_blur(container: &[u8]) -> bool {
    const NAME: &[u8] = b"PS_GaussianAberrativePrePass";
    container.windows(NAME.len()).any(|w| w == NAME)
}

/// Called for draws of the full-screen blur: notes the frame.
pub(crate) fn note_screen_blur() {
    SCREEN_BLUR_FRAME.store(crate::frame::current() + 1, Relaxed);
}

/// `VICTORY_FG_BLUR_RESET` (on unless `0`).
fn blur_reset_on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("VICTORY_FG_BLUR_RESET").map_or(true, |v| v.trim() != "0"))
}

/// Whether `noted` (a [`SCREEN_BLUR_FRAME`] value, frame + 1) is frame `now`
/// or one of the two before it (the present can come before or after the
/// frame count moves on), as PR #2746 has it.
fn blur_within(noted: u64, now: u64) -> bool {
    noted != 0 && now < noted + 2
}

/// Whether the picture is the blurred world behind a menu. The title still
/// gives the depth and motion vectors of the sharp scene under it, and frame
/// generation moved the blurred picture along their edges: black cracks and
/// smears along the outlines of what is behind the menu, in the generated
/// frames, for as long as the weapon wheel was held (PR #2746: RTX 3090,
/// FSR 3 2x, 11 of 53 captures with the wheel open damaged; 0 of 74 with the
/// history reset in those frames). Normal play is untouched.
/// `VICTORY_FG_BLUR_RESET=0`: not.
fn screen_blur_recent() -> bool {
    blur_reset_on() && blur_within(SCREEN_BLUR_FRAME.load(Relaxed), crate::frame::current())
}

/// What is kept from present to present: the contexts (boxed, for their
/// addresses are handed out: the frame generation one to the swap chain's
/// callback), the sizes the frame generation context was made for, and the
/// frame ids.
struct Live {
    swap_chain_context: Box<Context>,
    /// The swap chain (not a reference of ours: the presenter holds it).
    swap_chain: *mut c_void,
    /// The context and what it was made for: display and largest render size,
    /// back buffer format, flags, and the format of the colour without the
    /// interface (unknown: none was known).
    framegen: Option<(
        Box<Context>,
        [u32; 2],
        [u32; 2],
        DXGI_FORMAT,
        u32,
        DXGI_FORMAT,
    )>,
    frame_id: u64,
    /// The frame generation context could not be made for these sizes.
    refused: Option<([u32; 2], [u32; 2])>,
}

// SAFETY: FidelityFX contexts, used under the lock by one thread at a time.
unsafe impl Send for Live {}

static LIVE: Mutex<Option<Live>> = Mutex::new(None);

fn live() -> std::sync::MutexGuard<'static, Option<Live>> {
    LIVE.lock().unwrap_or_else(|e| e.into_inner())
}

/// `VICTORY_FSR_FRAMEGEN=1`.
pub(crate) fn asked_from_env() -> bool {
    std::env::var("VICTORY_FSR_FRAMEGEN").is_ok_and(|v| v.trim() == "1")
}

/// `VICTORY_FIDELITYFX_DIR`, or a `fidelityfx` folder beside our exe.
pub(crate) fn dir_from_env() -> PathBuf {
    match std::env::var_os("VICTORY_FIDELITYFX_DIR").filter(|v| !v.is_empty()) {
        Some(dir) => PathBuf::from(dir),
        None => std::env::current_exe()
            .ok()
            .and_then(|exe| exe.parent().map(|d| d.join("fidelityfx")))
            .unwrap_or_else(|| PathBuf::from("fidelityfx")),
    }
}

/// Loads AMD's DLLs from `dir` (signatures checked first); whether they are in.
pub(crate) fn init(dir: &Path) -> bool {
    match load(dir) {
        Ok(ffx) => {
            let _ = FFX.set(ffx);
            tracing::info!(folder = %dir.display(), "FSR 3 frame generation: AMD's FidelityFX DLLs loaded (signatures valid)");
            true
        }
        Err(why) => {
            tracing::warn!(folder = %dir.display(), "FSR 3 frame generation: {why}; it stays off");
            false
        }
    }
}

fn load(dir: &Path) -> Result<Ffx, String> {
    use windows_sys::Win32::System::LibraryLoader::{
        GetProcAddress, LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR, LOAD_LIBRARY_SEARCH_SYSTEM32,
        LoadLibraryExW,
    };
    let open = |name: &str| -> Result<Library, String> {
        let path = dir.join(name);
        if !path.is_file() {
            return Err(format!("{} is missing", path.display()));
        }
        super::verify_signature(&path)?;
        let file = super::wide(&path);
        // Its own folder and System32 only, never the current folder.
        // SAFETY: a NUL-terminated full path.
        let module = unsafe {
            LoadLibraryExW(
                file.as_ptr(),
                std::ptr::null_mut(),
                LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32,
            )
        };
        if module.is_null() {
            return Err(format!(
                "{name} did not load ({})",
                std::io::Error::last_os_error()
            ));
        }
        Ok(Library(module))
    };
    // The effect first, by its full path: the loader then finds it in.
    let framegen = open(FRAMEGEN)?;
    let loader = open(LOADER)?;
    let module = loader.0;
    let find = |name: &CStr| {
        // SAFETY: a loaded module and a NUL-terminated name.
        unsafe { GetProcAddress(module, name.as_ptr().cast()) }
            .map(|f| f as *const c_void)
            .ok_or_else(|| format!("{LOADER} has no {}", name.to_string_lossy()))
    };
    macro_rules! get {
        ($name:literal, $t:ty) => {
            // SAFETY: the export of that name has the header's signature.
            unsafe { std::mem::transmute::<*const c_void, $t>(find($name)?) }
        };
    }
    let query = find(c"ffxQuery").ok().map(|f| {
        // SAFETY: the export of that name has the header's signature.
        unsafe { std::mem::transmute::<*const c_void, Query>(f) }
    });
    let analytical = if super::pc_fsr::ready() {
        let query = get!(c"ffxQuery", Query);
        Some((
            analytical_provider(query, CREATE_FRAMEGENERATION)?,
            analytical_provider(query, CREATE_SWAPCHAIN_FOR_HWND_DX12)?,
        ))
    } else {
        None
    };
    Ok(Ffx {
        create: get!(c"ffxCreateContext", Create),
        destroy: get!(c"ffxDestroyContext", Destroy),
        configure: get!(c"ffxConfigure", Configure),
        dispatch: get!(c"ffxDispatch", Dispatch),
        analytical,
        query,
        _loader: loader,
        _framegen: framegen,
    })
}

// Ours, after AMD GPUOpen's FSR frame generation guidance (best from 60 fps
// before interpolation, sub-30 should be avoided): `VICTORY_FG_MIN_FPS=<n>`.
/// `VICTORY_FG_MIN_FPS=<n>`: frame generation makes no frames while the real
/// frame rate is under `n` (off below `n - 2`, on again from `n + 2`, measured
/// over about a second). At a low base rate a fast object moves so far
/// between two real frames that the generated one shows it twice. Off when
/// unset or `0` (opt-in: the shown frame rate drops while it holds).
fn min_fps() -> Option<f64> {
    static MIN: OnceLock<Option<f64>> = OnceLock::new();
    *MIN.get_or_init(|| {
        let min = min_fps_from(std::env::var("VICTORY_FG_MIN_FPS").ok().as_deref());
        if let Some(min) = min {
            tracing::info!(
                min,
                hysteresis = MIN_FPS_HYSTERESIS,
                "FSR 3 frame generation makes no frames while the real frame rate is low (VICTORY_FG_MIN_FPS)"
            );
        }
        min
    })
}

/// `VICTORY_FG_MIN_FPS`'s threshold: a positive number, else none.
fn min_fps_from(value: Option<&str>) -> Option<f64> {
    value
        .and_then(|v| v.trim().parse::<f64>().ok())
        .filter(|n| n.is_finite() && *n > 0.0)
}

/// Frames a second either side of `VICTORY_FG_MIN_FPS` before it switches.
const MIN_FPS_HYSTERESIS: f64 = 2.0;
/// How long the real frame rate is measured over before each decision.
const MIN_FPS_WINDOW_MS: f64 = 1000.0;

/// [`min_fps`]'s state: whether frame generation may run, and the real
/// presents counted in the current window.
#[derive(Debug)]
struct MinFpsGate {
    min: f64,
    open: bool,
    window_start: Option<f64>,
    frames: u32,
}

impl MinFpsGate {
    fn new(min: f64) -> Self {
        Self {
            min,
            open: true,
            window_start: None,
            frames: 0,
        }
    }

    /// A real present at `now_ms`: the measured frame rate when the gate
    /// switched with it.
    fn frame(&mut self, now_ms: f64) -> Option<f64> {
        let Some(start) = self.window_start else {
            self.window_start = Some(now_ms);
            self.frames = 0;
            return None;
        };
        self.frames += 1;
        let elapsed = now_ms - start;
        if elapsed < MIN_FPS_WINDOW_MS {
            return None;
        }
        let fps = f64::from(self.frames) * 1000.0 / elapsed;
        self.window_start = Some(now_ms);
        self.frames = 0;
        let open = if self.open {
            fps >= self.min - MIN_FPS_HYSTERESIS
        } else {
            fps >= self.min + MIN_FPS_HYSTERESIS
        };
        (open != self.open).then(|| {
            self.open = open;
            fps
        })
    }
}

/// Whether [`min_fps`] lets frame generation run at this real present, and
/// whether it just opened again (its history then starts again).
fn min_fps_allows() -> (bool, bool) {
    let Some(min) = min_fps() else {
        return (true, false);
    };
    static GATE: Mutex<Option<MinFpsGate>> = Mutex::new(None);
    static START: OnceLock<std::time::Instant> = OnceLock::new();
    let now_ms = START
        .get_or_init(std::time::Instant::now)
        .elapsed()
        .as_secs_f64()
        * 1000.0;
    let mut gate = GATE.lock().unwrap_or_else(|e| e.into_inner());
    let gate = gate.get_or_insert_with(|| MinFpsGate::new(min));
    let switched = gate.frame(now_ms);
    if let Some(fps) = switched {
        tracing::info!(
            on = gate.open,
            real_fps = format_args!("{fps:.1}"),
            min,
            "FSR 3 frame generation: switched by the real frame rate (VICTORY_FG_MIN_FPS)"
        );
    }
    (gate.open, switched.is_some() && gate.open)
}

/// Whether the title's upscalings are to be noted for us: the DLLs are in and
/// DLSS Frame Generation does not have the presents.
pub(crate) fn noting() -> bool {
    FFX.get().is_some() && !super::FG_READY.load(Acquire)
}

/// Whether the last present wanted generated frames (on, not held off by
/// `VICTORY_FG_MIN_FPS`): only then are its inputs worth copying at the
/// upscaling (`VICTORY_FG_SNAPSHOT`).
pub(crate) fn generation_wanted() -> bool {
    WANTED.load(Relaxed)
}

/// Whether the presents go through FidelityFX's swap chain (frame generation
/// can be switched while the title runs).
pub(crate) fn live_swap_chain() -> bool {
    SWAP_CHAIN.load(Acquire)
}

/// Frames shown for each one rendered while FidelityFX's swap chain has the
/// presents: [`multiplier`] while frame generation runs, 1 while it is off;
/// `None` without that swap chain (DLSS Frame Generation's count then).
/// (Was `Some(1)` whenever the swap chain existed: the F3 panel said
/// "FRAME GEN OFF" with FSR frame generation on.)
pub(crate) fn shown_per_frame() -> Option<u32> {
    SWAP_CHAIN
        .load(Relaxed)
        .then(|| if enabled() { multiplier() } else { 1 })
}

/// Frames generated per real one by the last accepted generation dispatch
/// (`numGeneratedFrames` as the swap chain asked it; 0: none yet).
static LAST_REQUESTED: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// Frames presented for each one rendered with frame generation on: one
/// plus what the swap chain asks the callback to generate. FidelityFX SDK
/// 2.4.0's frame interpolation swap chain (3.1.7) always asks for one
/// (FrameInterpolationSwapchainDX12.cpp: `desc.numGeneratedFrames = 1`), so
/// 2 (and 2 before the first dispatch); never more than its 4 outputs + 1.
fn multiplier() -> u32 {
    multiplier_of(LAST_REQUESTED.load(Relaxed))
}

fn multiplier_of(requested: u32) -> u32 {
    1 + requested.clamp(1, 4)
}

/// What the frame-rate texts show while FSR frame generation runs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Display {
    /// Frames presented a second, real and generated.
    pub(crate) shown_fps: f64,
    /// Frames the title rendered a second.
    pub(crate) real_fps: f64,
    /// Frames presented per real one ([`multiplier`]).
    pub(crate) multiplier: u32,
    /// `shown_fps` is the swap chain's own count; else an estimate from
    /// the presents with frame generation on.
    pub(crate) measured: bool,
}

/// The frame-rate meter of [`after_present`]: since when, real presents and
/// those with frame generation on, and the swap chain's counts then.
struct Meter {
    since: Option<std::time::Instant>,
    real: u32,
    generated: u32,
    counts: Counts,
}

/// The swap chain's present counts: `GetFrameStatistics`' `PresentCount`,
/// and `GetLastPresentCount` (when statistics are not available, e.g.
/// windowed or disjoint). FidelityFX's swap chain forwards both to the real
/// DXGI swap chain, which its presenter thread presents real and generated
/// frames on.
#[derive(Clone, Copy, Default)]
struct Counts {
    statistics: Option<u32>,
    last: Option<u32>,
}

static METER: Mutex<Meter> = Mutex::new(Meter {
    since: None,
    real: 0,
    generated: 0,
    counts: Counts {
        statistics: None,
        last: None,
    },
});
static DISPLAY: Mutex<Option<Display>> = Mutex::new(None);

// From ReTerryDavis/ReVIctory 81a5b56a framegen.rs (`presented_rate`,
// `Swap::after_present`): the presented frame rate from the swap chain's own
// count over about a second, kept only if plausible; else an estimate,
// marked as one.
/// Frames presented a second from counts `before`..`after` over `seconds`,
/// if plausible for `real` frames rendered with up to `multiplier` shown per
/// one (a frame's worth of slack each way: the presenter thread runs behind).
fn presented_rate(
    before: u32,
    after: u32,
    real: u32,
    multiplier: u32,
    seconds: f64,
) -> Option<f64> {
    let shown = after.wrapping_sub(before);
    let low = real.saturating_sub(multiplier);
    let high = real.saturating_mul(multiplier).saturating_add(multiplier);
    (seconds > 0.0 && real > 0 && (low..=high).contains(&shown)).then(|| f64::from(shown) / seconds)
}

/// Frames presented a second without a count: each present with frame
/// generation on (`share` of them) shows `multiplier - 1` generated ones.
fn estimated_rate(real_fps: f64, share: f64, multiplier: u32) -> f64 {
    real_fps * (1.0 + share.clamp(0.0, 1.0) * f64::from(multiplier.saturating_sub(1)))
}

/// `VICTORY_FSR_PRESENT_STATS`: 1 (default), the presentation cadence
/// ([`Cadence`]) in a line every 5 s; 2, also each sample; 0, not sampled.
fn present_stats() -> u8 {
    static MODE: OnceLock<u8> = OnceLock::new();
    *MODE.get_or_init(|| {
        match std::env::var("VICTORY_FSR_PRESENT_STATS")
            .ok()
            .as_deref()
            .map(str::trim)
        {
            Some("0") => 0,
            Some("2") => 2,
            _ => 1,
        }
    })
}

/// The presentation cadence of the real DXGI swap chain behind FidelityFX's
/// (real and generated frames), sampled after each of our presents: the
/// last present DXGI says was shown and the refresh it was shown at.
///
/// From trustno1-coder/VIctory-NVIDIA #3913 (7b35bc13; there off by default
/// and one log line per sample, here counted into a line every 5 s): for
/// two samples whose present ids follow each other, the refreshes between
/// them; more than 2 means a shown frame stayed up for 3 refreshes or more
/// (a stutter the frame rate does not show). There: 5800X3D + RTX 3080 Ti,
/// 60 Hz, FSR 3 x2, 14 of 79 such gaps over 2 refreshes, two of 6. The
/// samples can repeat or skip ids; only adjacent ids are compared. Plain
/// queries, no wait: logging only, the pacing is not changed.
#[derive(Default)]
struct Cadence {
    since: Option<std::time::Instant>,
    /// The last sample: present id and its refresh.
    last: Option<(u32, u32)>,
    samples: u32,
    failed: u32,
    repeated: u32,
    adjacent: u32,
    over_two: u32,
    longest: u32,
}

impl Cadence {
    /// A sample (`None`: DXGI had no statistics, e.g. disjoint).
    fn note(&mut self, sample: Option<(u32, u32)>) {
        let Some((id, refresh)) = sample else {
            self.failed += 1;
            self.last = None;
            return;
        };
        self.samples += 1;
        if let Some((last_id, last_refresh)) = self.last {
            if id == last_id {
                self.repeated += 1;
            } else if id == last_id.wrapping_add(1) {
                let gap = refresh.wrapping_sub(last_refresh);
                // (A refresh count that went back is not a gap.)
                if gap < 1 << 16 {
                    self.adjacent += 1;
                    self.over_two += u32::from(gap > 2);
                    self.longest = self.longest.max(gap);
                }
            }
        }
        self.last = Some((id, refresh));
    }

    /// The line's text; counting starts again (the last sample is kept).
    fn line(&mut self) -> String {
        let text = format!(
            "FSR presentation cadence (VICTORY_FSR_PRESENT_STATS): {} samples ({} without statistics, {} repeated), \
             {} with the present after the last one, {} of them over 2 refreshes after it, the longest {} refreshes",
            self.samples, self.failed, self.repeated, self.adjacent, self.over_two, self.longest
        );
        *self = Cadence {
            since: self.since,
            last: self.last,
            ..Cadence::default()
        };
        text
    }
}

static CADENCE: Mutex<Cadence> = Mutex::new(Cadence {
    since: None,
    last: None,
    samples: 0,
    failed: 0,
    repeated: 0,
    adjacent: 0,
    over_two: 0,
    longest: 0,
});

/// Samples [`Cadence`] after a present.
fn sample_cadence(swap_chain: &IDXGISwapChain3, now: std::time::Instant) {
    let mode = present_stats();
    if mode == 0 {
        return;
    }
    let mut stats = DXGI_FRAME_STATISTICS::default();
    // SAFETY: a plain query of our live swap chain; FidelityFX's forwards it
    // to the real one and reports the latest data without waiting.
    let sample = unsafe { swap_chain.GetFrameStatistics(&mut stats) }
        .ok()
        .map(|()| (stats.PresentCount, stats.PresentRefreshCount));
    if mode == 2 {
        tracing::info!(
            generation_on = ON.load(Relaxed),
            present_id = sample.map(|s| s.0),
            refresh = sample.map(|s| s.1),
            sync_refresh = stats.SyncRefreshCount,
            sync_qpc = stats.SyncQPCTime,
            "FSR DXGI present sample"
        );
    }
    let mut cadence = CADENCE.lock().unwrap_or_else(|e| e.into_inner());
    cadence.note(sample);
    let since = *cadence.since.get_or_insert(now);
    if now.duration_since(since) >= std::time::Duration::from_secs(5) {
        cadence.since = Some(now);
        let text = cadence.line();
        drop(cadence);
        tracing::info!("{text}");
    }
}

/// After each of our Presents on FidelityFX's swap chain: counts it, and
/// about once a second reads how many the swap chain presented.
pub(crate) fn after_present(swap_chain: &IDXGISwapChain3) {
    if !SWAP_CHAIN.load(Relaxed) {
        return;
    }
    sample_cadence(swap_chain, std::time::Instant::now());
    let mut meter = METER.lock().unwrap_or_else(|e| e.into_inner());
    let now = std::time::Instant::now();
    let since = *meter.since.get_or_insert(now);
    meter.real += 1;
    meter.generated += u32::from(ON.load(Relaxed));
    let seconds = now.duration_since(since).as_secs_f64();
    if seconds < 1.0 {
        return;
    }
    let mut stats = DXGI_FRAME_STATISTICS::default();
    // SAFETY: plain queries of our live swap chain.
    let counts = Counts {
        statistics: unsafe { swap_chain.GetFrameStatistics(&mut stats) }
            .ok()
            .map(|()| stats.PresentCount),
        last: unsafe { swap_chain.GetLastPresentCount() }.ok(),
    };
    let multiplier = multiplier();
    let rate = |before: Option<u32>, after: Option<u32>| {
        presented_rate(before?, after?, meter.real, multiplier, seconds)
    };
    let measured = rate(meter.counts.statistics, counts.statistics)
        .or_else(|| rate(meter.counts.last, counts.last));
    let real_fps = f64::from(meter.real) / seconds;
    let share = f64::from(meter.generated) / f64::from(meter.real.max(1));
    *DISPLAY.lock().unwrap_or_else(|e| e.into_inner()) = (meter.generated > 0).then(|| Display {
        shown_fps: measured.unwrap_or_else(|| estimated_rate(real_fps, share, multiplier)),
        real_fps,
        multiplier,
        measured: measured.is_some(),
    });
    *meter = Meter {
        since: Some(now),
        real: 0,
        generated: 0,
        counts,
    };
}

/// The frame-rate texts' numbers while FSR frame generation runs (`None`
/// while it is off): the meter's, or before its first second an estimate
/// from `real_fps` (the caller's frame rate).
pub(crate) fn display(real_fps: f64) -> Option<Display> {
    if !enabled() {
        return None;
    }
    let metered = *DISPLAY.lock().unwrap_or_else(|e| e.into_inner());
    Some(metered.unwrap_or_else(|| {
        let multiplier = multiplier();
        Display {
            shown_fps: estimated_rate(real_fps, 1.0, multiplier),
            real_fps,
            multiplier,
            measured: false,
        }
    }))
}

/// The top frame-rate line's text while FSR frame generation runs (the
/// font has capitals, digits and a few marks only).
pub(crate) fn fps_line_text(d: &Display) -> String {
    let estimated = if d.measured { "" } else { ", EST." };
    format!(
        "FPS {:.1} (REAL {:.1} - GENERACION X{}{estimated})",
        d.shown_fps, d.real_fps, d.multiplier
    )
}

/// The F3 panel's frame generation line (at most 40 columns).
pub(crate) fn panel_text(d: &Display) -> String {
    let estimated = if d.measured { "" } else { " EST" };
    format!(
        "FSR GEN X{}  SHOWN {:.1}{estimated}  REAL {:.1}",
        d.multiplier, d.shown_fps, d.real_fps
    )
}

/// The provider frame generation runs (or, before its context is made, the
/// one it will be asked of), as FidelityFX names it: "3.1.6", "4.0.2".
static GENERATION_PROVIDER: Mutex<Option<String>> = Mutex::new(None);

fn note_generation_provider(name: &str) {
    *GENERATION_PROVIDER
        .lock()
        .unwrap_or_else(|e| e.into_inner()) = Some(name.to_owned());
}

pub(crate) fn generation_provider() -> Option<String> {
    GENERATION_PROVIDER
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
}

/// A provider's name as the texts show its version: "4.1.2", and "4.1.2*"
/// for a version the driver provides (AMD's manual, "FSR 4.1.2 *": the mark
/// is to be kept). None without a version in it.
fn shown_version(name: &str) -> Option<String> {
    let name = name.trim();
    let driver = name.ends_with('*');
    let core = name.trim_end_matches('*').trim();
    let core = core
        .strip_prefix("FSR")
        .or_else(|| core.strip_prefix("fsr"))
        .unwrap_or(core)
        .trim();
    version_of(core)?;
    let version: String = core
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.')
        .collect();
    (!version.is_empty()).then(|| format!("{version}{}", if driver { "*" } else { "" }))
}

/// Whether that provider is one of AMD's machine-learning ones (FSR 4 and up).
fn is_ml(name: &str) -> bool {
    shown_version(name)
        .and_then(|v| version_of(&v))
        .is_some_and(|v| v.0 >= 4)
}

/// "AMD FSR 4.1.2 (ML)", "AMD FSR 3.1.6"; `unknown` when FidelityFX gave no
/// name with a version.
fn label(name: Option<&str>, unknown: &str) -> String {
    match name.and_then(shown_version) {
        Some(v) if name.is_some_and(is_ml) => format!("AMD FSR {v} (ML)"),
        Some(v) => format!("AMD FSR {v}"),
        None => unknown.to_owned(),
    }
}

/// A Radeon RX 9000 card by its adapter name ("AMD Radeon RX 9060 XT"): the
/// series AMD's ML frame generation is for.
fn radeon_rx_9000(adapter: &str) -> bool {
    let name = adapter.to_ascii_uppercase();
    name.match_indices("RX 9").any(|(at, _)| {
        let digits = name[at + 3..]
            .bytes()
            .take_while(u8::is_ascii_digit)
            .count();
        digits == 4
    })
}

/// What the start's notice says of AMD FSR while its frame generation has the
/// presents: the versions FidelityFX really runs (`upscaler`: the PC
/// upscaler's provider, when it is `ready`; `generation`: the frame
/// generation's), and, where one of them is not FSR 4, why, in one line.
/// At most 52 characters a line, in the picture's letters.
///
/// AMD's FSR SDK 2.4.0 manual (2026-12-05): FSR Upscaling 4.1.2 "requires an
/// AMD Radeon RX 9000, RX 7000, RX 6000 Series discrete GPU" (or some Ryzen
/// AI processors); FSR Frame Generation 4.0.2 (ML) "an AMD Radeon RX 9000
/// Series GPU or later", and the camera in the world with every frame, which
/// this build gives only with `VICTORY_FG_ML=1` (off: not measured in play).
pub(crate) fn notice_lines(
    ready: bool,
    upscaler: Option<&str>,
    generation: Option<&str>,
    instead_of_dlss: bool,
    adapter: &str,
) -> Vec<String> {
    let generation_label = label(generation, "AMD FSR 3");
    let ml_generation = generation.is_some_and(is_ml);
    let mut first = if instead_of_dlss {
        format!("USING {generation_label} FRAME GEN INSTEAD: 2X AT MOST")
    } else if ml_generation {
        format!("FRAME GEN: {generation_label}, 2X AT MOST")
    } else {
        format!("FRAME GEN: {generation_label} (CHOSEN IN F1), 2X AT MOST")
    };
    if first.len() > 52 {
        first = format!("FRAME GEN: {generation_label}, 2X AT MOST");
    }
    let mut lines = vec![first];
    if !ready {
        lines.push("FSR 3 FRAME GEN NEEDS DLSS UPSCALING (ON)".into());
        return lines;
    }
    lines.push(format!(
        "UPSCALING: {}, NO DLSS REQUIRED",
        label(upscaler, "AMD PC FSR")
    ));
    // Why not FSR 4, where FidelityFX said what runs.
    let known = |name: Option<&str>| name.and_then(shown_version).is_some();
    if known(upscaler) && !upscaler.is_some_and(is_ml) {
        lines.push("NO FSR 4 FROM THIS CARD OR DRIVER (RX 6000 AND UP)".into());
    } else if known(upscaler) && known(generation) && !ml_generation {
        lines.push(
            if radeon_rx_9000(adapter) {
                "FSR 4 UPSCALES. ITS ML FRAME GEN IS NOT ON YET"
            } else {
                "FSR 4 UPSCALES. ITS ML FRAME GEN NEEDS AN RX 9000"
            }
            .into(),
        );
    }
    lines
}

/// The F3 panel's line of what AMD FSR runs (at most 40 columns).
pub(crate) fn versions_text(
    ready: bool,
    upscaler: Option<&str>,
    swap_chain: bool,
    generation: Option<&str>,
) -> String {
    let version = |name: Option<&str>, unknown: &str| {
        name.and_then(shown_version)
            .unwrap_or_else(|| unknown.to_owned())
    };
    let mut line = match (ready, swap_chain) {
        (false, false) => "NO PC FSR (THE GAME UPSCALES)".to_owned(),
        (false, true) => format!("FRAME GEN FSR {}", version(generation, "3")),
        (true, false) => format!("UPSCALE FSR {}  NO FSR FRAME GEN", version(upscaler, "?")),
        (true, true) => format!(
            "UPSCALE FSR {}  FRAME GEN FSR {}",
            version(upscaler, "?"),
            version(generation, "3")
        ),
    };
    line.truncate(40);
    line
}

/// [`versions_text`] of this run.
pub(crate) fn versions_line() -> String {
    versions_text(
        super::pc_fsr::ready(),
        super::pc_fsr::provider().as_deref(),
        SWAP_CHAIN.load(Relaxed),
        generation_provider().as_deref(),
    )
}

pub(crate) fn enabled() -> bool {
    SWAP_CHAIN.load(Relaxed) && ON.load(Relaxed)
}

/// FidelityFX's frame interpolation swap chain for `hwnd` on `queue`, of
/// provider `provider` (`None`: FidelityFX picks): its context and the swap
/// chain (with the reference FidelityFX gave us), or FidelityFX's code.
fn swap_chain_with(
    ffx: &Ffx,
    factory: &IDXGIFactory2,
    queue: &ID3D12CommandQueue,
    hwnd: HWND,
    desc: &DXGI_SWAP_CHAIN_DESC1,
    provider: Option<u64>,
) -> Result<(Box<Context>, *mut c_void), u32> {
    let mut made: *mut c_void = std::ptr::null_mut();
    let mut version = Version {
        header: Header::new(CREATE_SWAPCHAIN_VERSION_DX12),
        version: SWAPCHAIN_VERSION,
    };
    let mut create = CreateSwapChainForHwnd {
        header: Header::new(CREATE_SWAPCHAIN_FOR_HWND_DX12),
        swap_chain: &mut made,
        hwnd,
        desc,
        fullscreen: std::ptr::null(),
        factory: factory.as_raw(),
        queue: queue.as_raw(),
    };
    create.header.next = (&raw mut version).cast();
    let mut over = OverrideProvider {
        header: Header::new(5),
        id: 0,
    };
    if let Some(id) = provider {
        over.id = id;
        over.header.next = create.header.next;
        create.header.next = &raw mut over.header;
    }
    let mut context: Box<Context> = Box::new(std::ptr::null_mut());
    // SAFETY: filled descriptions that live through the call.
    let code = unsafe { (ffx.create)(&mut *context, (&raw mut create).cast(), std::ptr::null()) };
    if code != OK || made.is_null() {
        if !context.is_null() {
            // SAFETY: the context that call made, used by nobody else.
            unsafe { (ffx.destroy)(&mut *context, std::ptr::null()) };
        }
        return Err(if code == OK { u32::MAX } else { code });
    }
    Ok((context, made))
}

/// Our swap chain, made by FidelityFX for `hwnd` on `queue` (the frame
/// interpolation swap chain); `None` to make it as before (FSR 3 frame
/// generation not asked or not loaded, DLSS Frame Generation has it, or it
/// failed: then logged).
pub(crate) fn swap_chain(
    factory: &IDXGIFactory2,
    queue: &ID3D12CommandQueue,
    hwnd: HWND,
    desc: &DXGI_SWAP_CHAIN_DESC1,
) -> Option<IDXGISwapChain3> {
    let ffx = FFX.get()?;
    if super::FG_READY.load(Acquire) {
        tracing::info!("FSR 3 frame generation stays off: DLSS Frame Generation runs on this card");
        return None;
    }
    // From the GPUOpen FSR SDK 2.4 manual (frame interpolation swap chain,
    // Driver-Assisted Frame Pacing in 4.0.0): `VICTORY_FSR_PROVIDER`.
    let asked = swap_chain_provider_asked(std::env::var("VICTORY_FSR_PROVIDER").ok().as_deref());
    let listed = ffx.query.and_then(|query| {
        // SAFETY: a live queue; the reference is released when dropped.
        let mut device: Option<ID3D12Device> = None;
        let _ = unsafe { queue.GetDevice(&mut device) };
        let device = device
            .as_ref()
            .map_or(std::ptr::null_mut(), Interface::as_raw);
        match providers(query, CREATE_SWAPCHAIN_FOR_HWND_DX12, device) {
            Ok(list) => Some(list),
            Err(why) => {
                tracing::info!("FSR frame interpolation swap chain providers not listed: {why}");
                None
            }
        }
    });
    if let Some(list) = &listed {
        let names: Vec<&str> = list.iter().map(|p| p.1.as_str()).collect();
        tracing::info!(providers = ?names, asked = ?asked, "FSR frame interpolation swap chain providers FidelityFX lists (VICTORY_FSR_PROVIDER)");
    }
    let analytical = ffx.analytical.map(|(_, id)| id);
    let first = match asked {
        SwapChainProvider::Analytical => analytical,
        SwapChainProvider::Auto => None,
        SwapChainProvider::Newest => listed
            .as_deref()
            .and_then(newest)
            .map(|p| p.0)
            .or(analytical),
    };
    let (mut context, made) = match swap_chain_with(ffx, factory, queue, hwnd, desc, first) {
        Ok(made) => made,
        Err(code) if first != analytical => {
            tracing::warn!(
                code,
                asked = ?asked,
                "FSR frame generation: FidelityFX did not make the swap chain with the provider asked for (VICTORY_FSR_PROVIDER); made again with the FSR 3.x one"
            );
            match swap_chain_with(ffx, factory, queue, hwnd, desc, analytical) {
                Ok(made) => made,
                Err(code) => {
                    tracing::warn!(
                        code,
                        "FSR 3 frame generation: FidelityFX did not make the swap chain; made as before, frame generation off"
                    );
                    return None;
                }
            }
        }
        Err(code) => {
            tracing::warn!(
                code,
                "FSR 3 frame generation: FidelityFX did not make the swap chain; made as before, frame generation off"
            );
            return None;
        }
    };
    // Which provider runs it, as FidelityFX says.
    let running = ffx.query.and_then(|query| provider_of(query, &mut context));
    match &running {
        Some((id, name)) => tracing::info!(
            provider = %name,
            id = format_args!("{id:#x}"),
            "FSR frame interpolation swap chain provider running (4.x: driver-assisted pacing where the driver, display mode and VSync allow; 3.x: its own pacing)"
        ),
        None => tracing::info!(
            "FSR frame interpolation swap chain provider: FidelityFX did not say which"
        ),
    }
    // SAFETY: the swap chain FidelityFX made, with the reference it gave us.
    let swap_chain = unsafe { IDXGISwapChain4::from_raw(made) };
    let swap_chain = match swap_chain.cast::<IDXGISwapChain3>() {
        Ok(s) => s,
        Err(e) => {
            tracing::warn!(error = %e, "FSR 3 frame generation: the swap chain has no IDXGISwapChain3");
            return None;
        }
    };
    // Only the FSR 3.x swap chain provider (the analytical one picked with the
    // PC upscaler) is tuned; another provider keeps its own pacing.
    let tuned = match &running {
        Some((_, name)) => name.starts_with("3."),
        None => ffx.analytical.is_some() && asked == SwapChainProvider::Analytical,
    };
    if tuned && ffx.analytical.is_some() {
        pacing(ffx, &mut context);
    } else if ffx.analytical.is_some() {
        tracing::info!(
            "FSR frame generation: the swap chain keeps its provider's own pacing (VICTORY_FSR_PACING applies to the 3.x provider only)"
        );
    }
    *live() = Some(Live {
        swap_chain_context: context,
        swap_chain: swap_chain.as_raw(),
        framegen: None,
        frame_id: 0,
        refused: None,
    });
    SWAP_CHAIN.store(true, Release);
    // The colour without the interface is copied in front of the title's interface composite, as for DLSS
    // Frame Generation (`VICTORY_FRAMEGEN_HUDLESS=0`: not).
    let hudless = std::env::var("VICTORY_FRAMEGEN_HUDLESS").map_or(true, |v| v.trim() != "0");
    super::HUDLESS_WANTED.store(hudless, Release);
    tracing::info!(
        width = desc.Width,
        height = desc.Height,
        format = desc.Format.0,
        "FSR 3 frame generation: our swap chain is FidelityFX's frame interpolation swap chain"
    );
    Some(swap_chain)
}

/// `ffxConfigureDescFrameGenerationSwapChainKeyValueDX12` (ffx_api_framegeneration_dx12.h).
#[repr(C)]
struct SwapChainKeyValue {
    header: Header,
    key: u64,
    u64: u64,
    ptr: *mut c_void,
}

/// `FfxApiSwapchainFramePacingTuning` (ffx_framegeneration_api_types.h).
#[repr(C)]
struct PacingTuning {
    safety_margin_ms: f32,
    variance_factor: f32,
    allow_hybrid_spin: bool,
    hybrid_spin_time: u32,
    allow_wait_for_single_object_on_fence: bool,
}

const CONFIGURE_SWAPCHAIN_KEYVALUE_DX12: u64 = 0x0003_0008;
const SWAPCHAIN_KEY_FRAMEPACINGTUNING: u64 = 2;

/// `VICTORY_FSR_PACING`: how the frame interpolation swap chain's presenter
/// waits. A list of `hybrid` and `fence` (both when unset); `spin`, `0` or
/// `off`: FidelityFX's defaults (both off: it spins). `hybrid` is dropped
/// with `VICTORY_TIMER_1MS=0` (a 15.6 ms timer tick would make its sleep
/// overshoot). Returns (hybrid, fence).
fn pacing_asked(value: Option<&str>, timer_1ms: Option<&str>) -> (bool, bool) {
    let asked = value.map_or_else(|| "hybrid,fence".to_owned(), str::to_ascii_lowercase);
    let has = |word: &str| asked.split([',', ' ', '+']).any(|w| w.trim() == word);
    let coarse_timer = timer_1ms.is_some_and(|v| v.trim() == "0");
    (has("hybrid") && !coarse_timer, has("fence"))
}

// From trustno1-coder/VIctory-NVIDIA PR #2371 (0bfab089): the presenter sleeps
// and waits for its fence instead of spinning (`VICTORY_FSR_PACING`). With
// FidelityFX's defaults its presenter spins until the next present is due and
// again on the fence. Measured there (RTX 3070 + i5-11600K, Series S, FSR 3 2x,
// 30 s of thread times): presenter 61 % -> 19.5 % of a logical processor,
// interpolation thread 46 % -> under 14 %, the process 853 % -> 765 %; the
// frame rate within run-to-run noise. Not measured on this port's test PC.
// `safetyMarginInMs` and `varianceFactor` keep FidelityFX's values (0.1 / 0.1);
// `hybridSpinTime` 2 is the SDK's recommended minimum (timer ticks: 1 ms with
// victory-hle's timeBeginPeriod(1)). Picture and generated frames unchanged.
fn pacing(ffx: &Ffx, context: &mut Context) {
    let (hybrid, fence) = pacing_asked(
        std::env::var("VICTORY_FSR_PACING").ok().as_deref(),
        std::env::var("VICTORY_TIMER_1MS").ok().as_deref(),
    );
    if !hybrid && !fence {
        tracing::info!(
            "FSR 3 frame generation: the presenter keeps FidelityFX's spinning pacing (VICTORY_FSR_PACING)"
        );
        return;
    }
    let mut tuning = PacingTuning {
        safety_margin_ms: 0.1,
        variance_factor: 0.1,
        allow_hybrid_spin: hybrid,
        hybrid_spin_time: 2,
        allow_wait_for_single_object_on_fence: fence,
    };
    let desc = SwapChainKeyValue {
        header: Header::new(CONFIGURE_SWAPCHAIN_KEYVALUE_DX12),
        key: SWAPCHAIN_KEY_FRAMEPACINGTUNING,
        u64: 0,
        ptr: (&raw mut tuning).cast(),
    };
    // SAFETY: the swap chain context just made, and a description (and the
    // tuning it points at) that live through the call; FidelityFX copies it.
    let code = unsafe { (ffx.configure)(context, (&raw const desc).cast()) };
    if code == OK {
        tracing::info!(
            hybrid,
            fence,
            "FSR 3 frame generation: the presenter sleeps and waits for its fence instead of spinning (VICTORY_FSR_PACING=spin: not)"
        );
    } else {
        tracing::warn!(
            code,
            hybrid,
            fence,
            "FSR 3 frame generation: the presenter's pacing was not tuned; FidelityFX's defaults stay"
        );
    }
}

/// The swap chain's buffers are about to be made again (everything sent has
/// run): the frame generation context goes, and is made again for the new
/// size at the next present with an upscaling.
pub(crate) fn resizing() {
    let Some(ffx) = FFX.get() else { return };
    // (Made again at the next upscaling, for its size.)
    super::release_fg_snapshots();
    let mut live = live();
    if let Some(live) = live.as_mut()
        && retire(ffx, live)
    {
        tracing::info!("FSR 3 frame generation: its context goes with the swap chain's buffers");
    }
}

/// The frame generation context goes: the swap chain is told to stop calling
/// it and its presents in flight are waited for first. Whether there was one.
fn retire(ffx: &Ffx, live: &mut Live) -> bool {
    let Some((mut context, ..)) = live.framegen.take() else {
        return false;
    };
    live.frame_id += 1;
    let mut off = ConfigureFrameGeneration {
        header: Header::new(CONFIGURE_FRAMEGENERATION),
        swap_chain: live.swap_chain,
        present_callback: std::ptr::null(),
        present_callback_user: std::ptr::null_mut(),
        frame_generation_callback: None,
        frame_generation_callback_user: std::ptr::null_mut(),
        frame_generation_enabled: false,
        allow_async_workloads: false,
        hudless_color: Resource::NONE,
        flags: 0,
        only_present_generated: false,
        generation_rect: Rect::default(),
        frame_id: live.frame_id,
    };
    let mut wait = Header::new(DISPATCH_WAIT_FOR_PRESENTS_DX12);
    // SAFETY: our contexts and filled descriptions; nothing of ours uses the
    // frame generation context after this.
    unsafe {
        (ffx.configure)(&mut *context, (&raw mut off).cast());
        (ffx.dispatch)(&mut *live.swap_chain_context, &raw mut wait);
        (ffx.destroy)(&mut *context, std::ptr::null());
    }
    live.refused = None;
    ON.store(false, Relaxed);
    true
}

unsafe extern "C" fn generate(params: *mut Header, user: *mut c_void) -> u32 {
    let Some(ffx) = FFX.get() else { return 1 };
    if params.is_null() || user.is_null() {
        GENERATION.record(1, 0, false, 0);
        return 1;
    }
    // SAFETY: SDK-owned callback descriptor; only decode the pinned type.
    let header = unsafe { &*params };
    if header.kind != 0x0002_0003 {
        GENERATION.record(1, 0, false, 0);
        once!(
            warn,
            kind = header.kind,
            "FSR generation callback has an unsupported description"
        );
        return 1;
    }
    // SAFETY: this callback/type uses the SDK 2.4.0 layout above.
    let description = unsafe { &*params.cast::<GenerateDescription>() };
    let requested = description.requested_frames;
    let reset = description.reset;
    if requested > 4 {
        GENERATION.record(1, 0, reset, 0);
        once!(
            warn,
            requested,
            "FSR generation callback exceeds the SDK output-array bound"
        );
        return 1;
    }
    let began = std::time::Instant::now();
    // SAFETY: `user` is the boxed frame generation context the configuration
    // named; `params` the swap chain's dispatch description.
    let code = unsafe { (ffx.dispatch)(user.cast(), params) };
    GENERATION.record(code, requested, reset, began.elapsed().as_micros() as u64);
    if code == OK && requested > 0 {
        LAST_REQUESTED.store(requested, Relaxed);
    }
    if code != OK {
        once!(
            warn,
            code,
            "AMD FSR generation dispatch failed; enabled presents alone do not prove generated work"
        );
    }
    code
}

/// Into `list` (the last list before our Present, on the same queue): with a
/// fresh upscaling, the frame's prepare dispatch from its depth and motion
/// vectors, and the frame's configuration (frame generation on or off), for
/// the back buffer of `size` and `format`.
///
/// `base` is the texture presented and its state; `two_planes`: the interface
/// is a plane of its own composed over it (Series S), so `base` is the colour
/// without the interface. Otherwise (Series X) that is the copy taken in front
/// of the title's interface composite. FidelityFX tells the interface (and our
/// panel and menu, drawn after) from the scene by it and does not move it with
/// the scene.
pub(crate) fn before_present(
    device: &ID3D12Device,
    swap_chain: &IDXGISwapChain3,
    list: &ID3D12GraphicsCommandList,
    size: [u32; 2],
    format: DXGI_FORMAT,
    base: (&ID3D12Resource, u32),
    two_planes: bool,
) {
    if !SWAP_CHAIN.load(Acquire) {
        return;
    }
    let Some(ffx) = FFX.get() else { return };
    // (Taken at every present: the copies of a texture not presented go.)
    let hudless: Option<(ID3D12Resource, u32)> = if two_planes {
        Some((base.0.clone(), base.1))
    } else if super::hudless_wanted() {
        super::hudless_for(base.0).map(|copy| (copy, D3D12_RESOURCE_STATE_COPY_DEST.0 as u32))
    } else {
        None
    };
    // Of the back buffer's size only (FidelityFX compares the two pixel by pixel).
    let hudless = hudless.filter(|(t, _)| {
        // SAFETY: a live texture.
        let desc = unsafe { t.GetDesc() };
        let same = [desc.Width as u32, desc.Height] == size;
        if !same {
            once!(warn, hudless = ?[desc.Width as u32, desc.Height], back_buffer = ?size, "FSR 3 frame generation: the colour without the interface is not the back buffer's size; the interface moves with the scene");
        }
        same
    });
    let hudless_format = hudless.as_ref().map_or(DXGI_FORMAT_UNKNOWN, |(t, _)| {
        // SAFETY: a live texture.
        unsafe { t.GetDesc() }.Format
    });
    let mut guard = live();
    let Some(live) = guard.as_mut() else { return };
    // The textures' states are those the submissions before this present
    // left: only the line of submissions orders the two.
    let line = crate::queue::line_on();
    if !line {
        once!(
            warn,
            "FSR 3 frame generation: the line of submissions did not start; frame generation stays off"
        );
    }
    let (fps_allows, fps_reopened) = min_fps_allows();
    let wanted = super::framegen_wanted() != 0 && line && fps_allows;
    WANTED.store(wanted, Relaxed);
    let fresh = if wanted { super::fresh_inputs() } else { None };
    // The context, made at the first upscaling (its sizes are the title's)
    // and again when they change.
    if let Some(inputs) = &fresh {
        let render = inputs.camera.render;
        let made_for = live
            .framegen
            .as_ref()
            .map(|(_, s, r, f, flags, h)| (*s, *r, *f, *flags, *h));
        let flags = create_flags(&inputs.camera, format);
        // (A frame without its copy keeps the context as it is.)
        let stale = made_for.is_some_and(|(s, r, f, fl, h)| {
            s != size
                || r[0] < render[0]
                || r[1] < render[1]
                || f != format
                || fl != flags
                || (hudless_format != DXGI_FORMAT_UNKNOWN && h != hudless_format)
        });
        if stale {
            // (Everything sent so far is waited for: what was recorded with
            // the old context has run.)
            crate::host::settle_now(crate::host::WHY_SYNC);
            retire(ffx, live);
            tracing::info!(display = ?size, max_render = ?render, "FSR 3 frame generation: its context is made again for other sizes");
        }
        if live.framegen.is_none() && live.refused != Some((size, render)) {
            match create_context(ffx, device, size, render, format, flags, hudless_format) {
                Some(context) => {
                    tracing::info!(
                        display = ?size,
                        max_render = ?render,
                        format = format.0,
                        hudless_format = hudless_format.0,
                        flags = format_args!("{flags:#x}"),
                        "FSR 3 frame generation: its context was made"
                    );
                    live.framegen = Some((context, size, render, format, flags, hudless_format));
                    live.refused = None;
                }
                None => live.refused = Some((size, render)),
            }
        }
    }
    let Some((context, ..)) = live.framegen.as_mut() else {
        PRESENTS_OFF.fetch_add(1, Relaxed);
        return;
    };
    live.frame_id += 1;
    let frame_id = live.frame_id;
    let debug = debug_flags();
    let mut prepared = false;
    let ml = crate::fg_camera::wanted();
    if ml
        && wanted
        && let Some(inputs) = &fresh
    {
        if crate::fg_camera::count(inputs.pose.is_some()) {
            tracing::warn!(
                "FSR ML frame generation: no camera for 600 frames; the analytical provider takes over"
            );
            crate::host::settle_now(crate::host::WHY_SYNC);
            retire(ffx, live);
            PRESENTS_OFF.fetch_add(1, Relaxed);
            return;
        }
    }
    let usable = fresh.as_ref().filter(|i| !ml || i.pose.is_some());
    // AMD's order is configure, prepare, generate: so with the ML provider.
    // The analytical one keeps the order it has run with here (prepare first).
    let early = (ml && wanted && usable.is_some()).then(|| {
        let area = super::bars::area(device, list, base, size);
        let code = configure_with(
            ffx, context, swap_chain, &hudless, true, debug, area, size, frame_id,
        );
        (area, code)
    });
    if let Some(inputs) = usable {
        let camera = inputs.camera;
        let depth = Resource::texture(&inputs.depth.0, inputs.depth.1);
        let motion = Resource::texture(&inputs.motion.0, inputs.motion.1);
        let mut prepare = PrepareV2 {
            header: Header::new(DISPATCH_PREPARE_V2),
            frame_id,
            flags: debug,
            command_list: list.as_raw(),
            render_size: camera.render.into(),
            jitter_offset: Floats {
                x: camera.jitter[0],
                y: camera.jitter[1],
            },
            motion_vector_scale: Floats {
                x: camera.motion_scale[0],
                y: camera.motion_scale[1],
            },
            frame_time_delta: inputs.frame_ms,
            reset: camera.reset
                || fps_reopened
                || {
                    let blur = screen_blur_recent();
                    if blur && BLUR_RESETS.fetch_add(1, Relaxed) == 0 {
                        tracing::info!(
                            "FSR 3 frame generation: a menu's full-screen blur is drawn; its history starts again in those frames (VICTORY_FG_BLUR_RESET=0: not)"
                        );
                    }
                    blur
                },
            // As the title gives them to its upscaler (FidelityFX's terms).
            camera_near: camera.near,
            camera_far: camera.far,
            camera_fov_angle_vertical: camera.fov_y,
            view_space_to_meters_factor: 1.0,
            depth,
            motion_vectors: motion,
            // (Placeholders, which the analytical provider does not read.)
            camera_position: inputs.pose.map_or([0.0; 3], |p| p.pos),
            camera_up: inputs.pose.map_or([0.0, 1.0, 0.0], |p| p.up),
            camera_right: inputs.pose.map_or([1.0, 0.0, 0.0], |p| p.right),
            camera_forward: inputs.pose.map_or([0.0, 0.0, 1.0], |p| p.forward),
        };
        // SAFETY: our context and a filled description of live textures in
        // the states they are in when `list` runs.
        let code = unsafe { (ffx.dispatch)(&mut **context, (&raw mut prepare).cast()) };
        if code == OK {
            prepared = true;
            once!(
                info,
                render = ?camera.render,
                output = ?camera.output,
                back_buffer = ?size,
                depth_state = format_args!("{:#x}", inputs.depth.1),
                motion_state = format_args!("{:#x}", inputs.motion.1),
                near = camera.near,
                far = camera.far,
                fov = camera.fov_y,
                jitter = ?camera.jitter,
                mvec_scale = ?camera.motion_scale,
                frame_ms = inputs.frame_ms,
                "FSR 3 frame generation: first frame prepared from depth and motion vectors"
            );
        } else {
            FAILED.fetch_add(1, Relaxed);
            once!(
                warn,
                code,
                "FSR 3 frame generation: the prepare dispatch failed"
            );
        }
    }
    let on = prepared && wanted;
    // From PL-VIP/sureVI f4f2412e (`VICTORY_FG_BARS=1`): without the black
    // bars of a cutscene, which the generated frames otherwise moved the
    // picture into (`super::bars`).
    let code = match early {
        Some((_, code)) if on => code,
        _ => {
            let area = if on {
                super::bars::area(device, list, base, size)
            } else {
                (0, size[1])
            };
            configure_with(
                ffx, context, swap_chain, &hudless, on, debug, area, size, frame_id,
            )
        }
    };
    if code != OK {
        once!(
            warn,
            code,
            "FSR 3 frame generation: the configuration failed"
        );
    }
    let on = on && code == OK;
    if ON.swap(on, Relaxed) != on {
        tracing::info!(on, frame_id, "FSR 3 frame generation switched");
    }
    if on {
        PRESENTS_ON.fetch_add(1, Relaxed);
        if hudless.is_some() {
            HUDLESS_GIVEN.fetch_add(1, Relaxed);
            once!(
                info,
                two_planes,
                "FSR 3 frame generation: first frame with the colour without the interface"
            );
        }
    } else {
        PRESENTS_OFF.fetch_add(1, Relaxed);
    }
}

/// `ffxConfigure` of the frame generation for this frame: the rows of the
/// picture in `(top, rows)` (`super::bars`).
#[allow(clippy::too_many_arguments)]
fn configure_with(
    ffx: &Ffx,
    context: &mut Box<Context>,
    swap_chain: &IDXGISwapChain3,
    hudless: &Option<(ID3D12Resource, u32)>,
    on: bool,
    debug: u32,
    (top, rows): (u32, u32),
    size: [u32; 2],
    frame_id: u64,
) -> u32 {
    let mut configure = ConfigureFrameGeneration {
        header: Header::new(CONFIGURE_FRAMEGENERATION),
        swap_chain: swap_chain.as_raw(),
        present_callback: std::ptr::null(),
        present_callback_user: std::ptr::null_mut(),
        frame_generation_callback: Some(generate),
        frame_generation_callback_user: (&raw mut **context).cast(),
        frame_generation_enabled: on,
        allow_async_workloads: false,
        hudless_color: match (hudless, on) {
            (Some((texture, state)), true) => Resource::texture(texture, *state),
            _ => Resource::NONE,
        },
        flags: debug,
        only_present_generated: false,
        generation_rect: Rect {
            left: 0,
            top: top as i32,
            width: size[0] as i32,
            height: rows as i32,
        },
        frame_id,
    };
    // SAFETY: our context and a filled description.
    unsafe { (ffx.configure)(&mut **context, (&raw mut configure).cast()) }
}

/// The generation context's provider was asked and logged.
static SAID: AtomicBool = AtomicBool::new(false);

fn create_context(
    ffx: &Ffx,
    device: &ID3D12Device,
    size: [u32; 2],
    render: [u32; 2],
    format: DXGI_FORMAT,
    flags: u32,
    hudless_format: DXGI_FORMAT,
) -> Option<Box<Context>> {
    let mut backend = CreateBackend {
        header: Header::new(CREATE_BACKEND_DX12),
        device: device.as_raw(),
    };
    // The colour without the interface in a format of its own (else the back buffer's is assumed).
    let mut hudless = Version {
        header: Header::new(CREATE_FRAMEGENERATION_HUDLESS),
        version: surface_format(hudless_format),
    };
    if hudless_format != DXGI_FORMAT_UNKNOWN && hudless_format != format {
        hudless.header.next = (&raw mut backend).cast();
    }
    let first_after_version: *mut Header =
        if hudless_format != DXGI_FORMAT_UNKNOWN && hudless_format != format {
            (&raw mut hudless).cast()
        } else {
            (&raw mut backend).cast()
        };
    let mut version = Version {
        header: Header::new(CREATE_FRAMEGENERATION_VERSION),
        version: FRAMEGENERATION_VERSION,
    };
    let mut create = CreateFrameGeneration {
        header: Header::new(CREATE_FRAMEGENERATION),
        flags,
        display_size: size.into(),
        max_render_size: render.into(),
        back_buffer_format: surface_format(format),
    };
    version.header.next = first_after_version;
    create.header.next = (&raw mut version).cast();
    let mut provider = OverrideProvider {
        header: Header::new(5),
        id: 0,
    };
    let ml = (crate::fg_camera::wanted())
        .then(|| ml_provider(ffx.query?, device.as_raw()))
        .flatten();
    if let Some(id) = ml.or(ffx.analytical.map(|(id, _)| id)) {
        provider.id = id;
        provider.header.next = create.header.next;
        create.header.next = &raw mut provider.header;
    }
    let mut context: Box<Context> = Box::new(std::ptr::null_mut());
    // SAFETY: filled descriptions that live through the call.
    let code = unsafe { (ffx.create)(&mut *context, (&raw mut create).cast(), std::ptr::null()) };
    if (code != OK || context.is_null()) && ml.is_some() {
        tracing::warn!(
            code,
            "FSR ML frame generation: its context was not made; the analytical provider instead"
        );
        // (The next context says which provider runs.)
        SAID.store(false, Relaxed);
        crate::fg_camera::give_up();
        return create_context(ffx, device, size, render, format, flags, hudless_format);
    }
    if ml.is_none() && crate::fg_camera::wanted() {
        tracing::warn!("FSR ML frame generation: no 4.x provider offered; the analytical one runs");
        crate::fg_camera::give_up();
    }
    if code != OK || context.is_null() {
        tracing::warn!(code, display = ?size, max_render = ?render, format = format.0, "FSR 3 frame generation: its context was not made; presents stay plain");
        return None;
    }
    // Which provider runs the generation, as FidelityFX says (once).
    if !SAID.swap(true, Relaxed)
        && let Some(query) = ffx.query
    {
        match provider_of(query, &mut context) {
            Some((id, name)) => {
                tracing::info!(provider = %name, id = format_args!("{id:#x}"), "FSR frame generation provider running");
                note_generation_provider(&name);
            }
            None => tracing::info!("FSR frame generation provider: FidelityFX did not say which"),
        }
    }
    Some(context)
}

/// The frame generation context's flags from the title's upscaler's (the
/// same meanings, other bits) and our back buffer.
fn create_flags(camera: &plan::Camera, format: DXGI_FORMAT) -> u32 {
    let mut flags = 0;
    if camera.flags & plan::FFX_DISPLAY_RESOLUTION_MOTION_VECTORS != 0 {
        flags |= FG_DISPLAY_RESOLUTION_MV;
    }
    if camera.flags & plan::FFX_MOTION_VECTORS_JITTER_CANCELLATION != 0 {
        flags |= FG_MV_JITTER_CANCELLATION;
    }
    if camera.flags & plan::FFX_DEPTH_INVERTED != 0 {
        flags |= FG_DEPTH_INVERTED;
    }
    if camera.flags & plan::FFX_DEPTH_INFINITE != 0 {
        flags |= FG_DEPTH_INFINITE;
    }
    // (The title's upscaler takes the scene before its tone mapping; what we
    // present is after it: high dynamic range only for a float back buffer.)
    if format == DXGI_FORMAT_R16G16B16A16_FLOAT {
        flags |= FG_HIGH_DYNAMIC_RANGE;
    }
    flags
}

/// `VICTORY_FSR_FRAMEGEN_DEBUG=1`: tear and pacing lines drawn.
fn debug_flags() -> u32 {
    static FLAGS: OnceLock<u32> = OnceLock::new();
    *FLAGS.get_or_init(|| {
        if std::env::var("VICTORY_FSR_FRAMEGEN_DEBUG").is_ok_and(|v| v.trim() == "1") {
            FG_DRAW_DEBUG_TEAR_LINES | FG_DRAW_DEBUG_PACING_LINES
        } else {
            0
        }
    })
}

/// A D3D12 state as FidelityFX names it.
fn ffx_state(state: u32) -> u32 {
    let s = D3D12_RESOURCE_STATES(state as i32);
    if s == D3D12_RESOURCE_STATE_COMMON {
        return STATE_COMMON;
    }
    let mut out = 0;
    if s.contains(D3D12_RESOURCE_STATE_UNORDERED_ACCESS) {
        out |= STATE_UNORDERED_ACCESS;
    }
    if s.contains(D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE) {
        out |= STATE_COMPUTE_READ;
    }
    if s.contains(D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE) {
        out |= STATE_PIXEL_READ;
    }
    if s.contains(D3D12_RESOURCE_STATE_COPY_SOURCE) {
        out |= STATE_COPY_SRC;
    }
    if s.contains(D3D12_RESOURCE_STATE_COPY_DEST) {
        out |= STATE_COPY_DEST;
    }
    if s.contains(D3D12_RESOURCE_STATE_RENDER_TARGET) {
        out |= STATE_RENDER_TARGET;
    }
    if s.contains(D3D12_RESOURCE_STATE_DEPTH_WRITE) || s.contains(D3D12_RESOURCE_STATE_DEPTH_READ) {
        out |= STATE_DEPTH_ATTACHMENT;
    }
    if out == 0 { STATE_COMMON } else { out }
}

/// `ffxApiGetSurfaceFormatDX12`.
fn surface_format(format: DXGI_FORMAT) -> u32 {
    match format {
        DXGI_FORMAT_R32G32B32A32_TYPELESS => 1,
        DXGI_FORMAT_R32G32B32A32_UINT => 2,
        DXGI_FORMAT_R32G32B32A32_FLOAT => 3,
        DXGI_FORMAT_R16G16B16A16_FLOAT => 4,
        DXGI_FORMAT_R32G32_FLOAT => 6,
        DXGI_FORMAT_R8_UINT
        | DXGI_FORMAT_X32_TYPELESS_G8X24_UINT
        | DXGI_FORMAT_X24_TYPELESS_G8_UINT => 7,
        DXGI_FORMAT_R32_UINT
        | DXGI_FORMAT_R24G8_TYPELESS
        | DXGI_FORMAT_D24_UNORM_S8_UINT
        | DXGI_FORMAT_R24_UNORM_X8_TYPELESS => 8,
        DXGI_FORMAT_R8G8B8A8_TYPELESS => 9,
        DXGI_FORMAT_R8G8B8A8_UNORM => 10,
        DXGI_FORMAT_R8G8B8A8_SNORM => 11,
        DXGI_FORMAT_R8G8B8A8_UNORM_SRGB => 12,
        DXGI_FORMAT_B8G8R8A8_TYPELESS => 13,
        DXGI_FORMAT_B8G8R8A8_UNORM => 14,
        DXGI_FORMAT_B8G8R8A8_UNORM_SRGB => 15,
        DXGI_FORMAT_R11G11B10_FLOAT => 16,
        DXGI_FORMAT_R10G10B10A2_UNORM => 17,
        DXGI_FORMAT_R16G16_FLOAT => 18,
        DXGI_FORMAT_R16G16_UINT => 19,
        DXGI_FORMAT_R16_FLOAT => 21,
        DXGI_FORMAT_R16_UINT => 22,
        DXGI_FORMAT_R16_UNORM | DXGI_FORMAT_D16_UNORM => 23,
        DXGI_FORMAT_R16_SNORM => 24,
        DXGI_FORMAT_R8_UNORM | DXGI_FORMAT_A8_UNORM => 25,
        DXGI_FORMAT_R8G8_UNORM => 26,
        DXGI_FORMAT_R8G8_UINT => 27,
        DXGI_FORMAT_R32_FLOAT
        | DXGI_FORMAT_D32_FLOAT
        | DXGI_FORMAT_R32G8X24_TYPELESS
        | DXGI_FORMAT_D32_FLOAT_S8X24_UINT
        | DXGI_FORMAT_R32_FLOAT_X8X24_TYPELESS => 28,
        DXGI_FORMAT_R9G9B9E5_SHAREDEXP => 29,
        DXGI_FORMAT_R16G16B16A16_TYPELESS => 30,
        DXGI_FORMAT_R32G32_TYPELESS => 31,
        DXGI_FORMAT_R10G10B10A2_TYPELESS => 32,
        DXGI_FORMAT_R16G16_TYPELESS => 33,
        DXGI_FORMAT_R16_TYPELESS => 34,
        DXGI_FORMAT_R8_TYPELESS => 35,
        DXGI_FORMAT_R8G8_TYPELESS => 36,
        DXGI_FORMAT_R32_TYPELESS => 37,
        DXGI_FORMAT_R8_SNORM => 39,
        _ => 0,
    }
}

/// For the frame-rate line: presents with FSR 3 frame generation on and off
/// since the last one, and prepare dispatches that failed; `None` if it is
/// not in use.
pub(crate) fn line_counts() -> Option<(u64, u64, u64, u64)> {
    // (Every tenth frame-rate line: about every ten seconds.)
    static LINES: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let due = LINES.fetch_add(1, Relaxed) % 10 == 9;
    (SWAP_CHAIN.load(Relaxed) && due).then(|| {
        let [calls, accepted, requested, resets, failed, micros] = GENERATION.take();
        tracing::info!(calls, accepted, requested_outputs = requested, resets, failed,
            cpu_recording_ms = micros as f64 / 1000.0,
            "AMD FSR generation callback work; outputs requested by accepted dispatches, not measured displayed frames");
        let [bars, whole] = super::bars::SEEN.each_ref().map(|n| n.swap(0, Relaxed));
        if bars + whole > 0 {
            tracing::info!(
                bars,
                whole,
                "FSR 3 frame generation's area (VICTORY_FG_BARS), presents since the last line: without black bars, the whole picture"
            );
        }
        (
            PRESENTS_ON.swap(0, Relaxed),
            PRESENTS_OFF.swap(0, Relaxed),
            FAILED.swap(0, Relaxed),
            HUDLESS_GIVEN.swap(0, Relaxed),
        )
    })
}

#[cfg(test)]
mod min_fps_tests {
    use super::*;

    /// `fps` real presents a second for `seconds`, from `start_ms`: the
    /// switches the gate made.
    fn run(gate: &mut MinFpsGate, start_ms: f64, fps: f64, seconds: f64) -> Vec<bool> {
        let frames = (fps * seconds) as u32;
        let mut switches = Vec::new();
        for n in 0..frames {
            if gate.frame(start_ms + f64::from(n) * 1000.0 / fps).is_some() {
                switches.push(gate.open);
            }
        }
        switches
    }

    #[test]
    fn min_fps_is_off_unless_a_positive_number() {
        assert_eq!(min_fps_from(None), None);
        assert_eq!(min_fps_from(Some("0")), None);
        assert_eq!(min_fps_from(Some("-3")), None);
        assert_eq!(min_fps_from(Some("abc")), None);
        assert_eq!(min_fps_from(Some(" 28 ")), Some(28.0));
    }

    #[test]
    fn gate_closes_below_and_opens_above_with_hysteresis() {
        let mut gate = MinFpsGate::new(28.0);
        assert!(run(&mut gate, 0.0, 40.0, 3.0).is_empty());
        assert!(gate.open);
        // Within the band: no switch.
        assert!(run(&mut gate, 3000.0, 27.0, 3.0).is_empty());
        assert_eq!(run(&mut gate, 6000.0, 20.0, 3.0), [false]);
        assert!(!gate.open);
        // Back within the band: stays closed.
        assert!(run(&mut gate, 9000.0, 29.0, 3.0).is_empty());
        assert!(!gate.open);
        assert_eq!(run(&mut gate, 12000.0, 35.0, 3.0), [true]);
        assert!(gate.open);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layouts_match_the_headers() {
        // x64 sizes of the C structures (FidelityFX SDK 2.x headers).
        assert_eq!(size_of::<Header>(), 16);
        assert_eq!(size_of::<ResourceDescription>(), 32);
        assert_eq!(size_of::<Resource>(), 48);
        assert_eq!(size_of::<CreateFrameGeneration>(), 40);
        assert_eq!(size_of::<CreateSwapChainForHwnd>(), 64);
        assert_eq!(
            std::mem::offset_of!(ConfigureFrameGeneration, hudless_color),
            64
        );
        assert_eq!(
            std::mem::offset_of!(ConfigureFrameGeneration, generation_rect),
            120
        );
        assert_eq!(
            std::mem::offset_of!(ConfigureFrameGeneration, frame_id),
            136
        );
        assert_eq!(size_of::<ConfigureFrameGeneration>(), 144);
        assert_eq!(size_of::<GenerateDescription>(), 312);
        assert_eq!(
            std::mem::offset_of!(GenerateDescription, requested_frames),
            264
        );
        assert_eq!(std::mem::offset_of!(GenerateDescription, frame_id), 304);
        assert_eq!(std::mem::offset_of!(PrepareV2, command_list), 32);
        assert_eq!(std::mem::offset_of!(PrepareV2, frame_time_delta), 64);
        assert_eq!(std::mem::offset_of!(PrepareV2, camera_near), 72);
        assert_eq!(std::mem::offset_of!(PrepareV2, depth), 88);
        assert_eq!(std::mem::offset_of!(PrepareV2, camera_position), 184);
        assert_eq!(size_of::<PrepareV2>(), 232);
        assert_eq!(size_of::<SwapChainKeyValue>(), 40);
        assert_eq!(size_of::<PacingTuning>(), 20);
        assert_eq!(std::mem::offset_of!(PacingTuning, hybrid_spin_time), 12);
        assert_eq!(
            std::mem::offset_of!(PacingTuning, allow_wait_for_single_object_on_fence),
            16
        );
    }

    #[test]
    fn the_menu_blur_is_known_by_its_name() {
        assert!(is_screen_blur(
            b"..PS_GaussianAberrativePrePass_63207683_Wrapped.."
        ));
        assert!(!is_screen_blur(b"..PS_LateComposite_f0b98a13_Wrapped.."));
        assert!(!is_screen_blur(b""));
    }

    #[test]
    fn the_blur_resets_its_frame_and_the_two_after() {
        // Never drawn.
        assert!(!blur_within(0, 0));
        assert!(!blur_within(0, 100));
        // Drawn in frame 100 (noted as 101).
        assert!(blur_within(101, 100));
        assert!(blur_within(101, 101));
        assert!(blur_within(101, 102));
        assert!(!blur_within(101, 103));
    }

    #[test]
    fn pacing_is_hybrid_and_fence_unless_asked_otherwise() {
        assert_eq!(pacing_asked(None, None), (true, true));
        assert_eq!(pacing_asked(Some("spin"), None), (false, false));
        assert_eq!(pacing_asked(Some("0"), None), (false, false));
        assert_eq!(pacing_asked(Some("off"), None), (false, false));
        assert_eq!(pacing_asked(Some("fence"), None), (false, true));
        assert_eq!(pacing_asked(Some(" Hybrid "), None), (true, false));
        assert_eq!(pacing_asked(Some("hybrid+fence"), Some("1")), (true, true));
        // A coarse system timer: no sleeping spin, the fence wait stays.
        assert_eq!(pacing_asked(None, Some("0")), (false, true));
    }

    #[test]
    fn generation_telemetry_counts_only_accepted_output_requests() {
        let meter = GenerationTelemetry::new();
        meter.record(OK, 1, false, 10);
        meter.record(1, 1, false, 20);
        meter.record(OK, 0, true, 30);
        assert_eq!(meter.take(), [3, 2, 1, 1, 1, 60]);
        assert_eq!(meter.take(), [0; 6]);
    }

    #[test]
    fn generation_telemetry_keeps_concurrent_callbacks() {
        let meter = GenerationTelemetry::new();
        std::thread::scope(|scope| {
            for _ in 0..4 {
                let meter = &meter;
                scope.spawn(move || {
                    for _ in 0..1000 {
                        meter.record(OK, 1, false, 1);
                    }
                });
            }
        });
        assert_eq!(meter.take(), [4000, 4000, 4000, 0, 0, 4000]);
    }

    fn facts(
        dlss: bool,
        dlss_fg_supported: bool,
        fsr_loaded: bool,
        _series_s: bool,
    ) -> super::super::Facts {
        super::super::Facts {
            adapter: "NVIDIA GeForce RTX 3080".into(),
            no_dlss: if dlss {
                None
            } else {
                Some(super::super::NoDlss::Card)
            },
            files_missing: false,
            dlss_fg_asked: true,
            dlss_fg_supported,
            fsr_asked: true,
            fsr_loaded,
            fsr_needs_dlss: !dlss,
        }
    }

    /// The start's notice: what runs and why, in lines the picture's box and font show.
    #[test]
    fn the_notice_says_what_the_card_does() {
        use super::super::notice_of;
        let shown = |lines: &[String]| {
            for l in lines {
                assert!(l.len() <= 52, "{l}");
                assert!(
                    l.bytes().all(|c| c.is_ascii_uppercase()
                        || c.is_ascii_digit()
                        || b" .,:()/->+!?_=*".contains(&c)),
                    "{l}"
                );
            }
        };
        let lines = |f, dlss_live, fsr_live| {
            let l = notice_of(&f, dlss_live, fsr_live)
                .into_iter()
                .map(|l| l.to_ascii_uppercase())
                .collect::<Vec<_>>();
            shown(&l);
            l.join("|")
        };
        // RTX 40/50: DLSS frame generation.
        let mut rtx40 = facts(true, true, true, false);
        rtx40.adapter = "NVIDIA GeForce RTX 4070".into();
        let rtx40 = lines(rtx40, true, false);
        assert!(
            rtx40.contains("FRAME GEN: DLSS, SUPPORTED") && !rtx40.contains("MOD"),
            "{rtx40}"
        );
        // RTX 20/30 with DLSS frame generation running: a mod unlocked it (MFG Unlocker).
        let unlocked = lines(facts(true, true, true, false), true, false);
        assert!(
            unlocked.contains("UNLOCKED BY A MOD") && !unlocked.contains("SUPPORTED HERE"),
            "{unlocked}"
        );
        // RTX 20/30 on Series X with DLSS: FSR 3 instead, 2X.
        let rtx30 = lines(facts(true, false, true, false), false, true);
        assert!(
            rtx30.contains("NOT ON THIS CARD") && rtx30.contains("FSR 3") && rtx30.contains("2X")
        );
        // No DLSS at all, either console: FSR 3 stays off, as the title stops without DLSS.
        for series_s in [false, true] {
            let amd = lines(facts(false, false, false, series_s), false, false);
            assert!(
                amd.contains("HAS NO DLSS") && amd.contains("NEEDS DLSS"),
                "{amd}"
            );
        }
        // A card with DLSS, only turned off: say so, not "this card".
        let mut off = facts(false, true, false, false);
        off.no_dlss = Some(super::super::NoDlss::TurnedOff);
        let off = lines(off, false, false);
        assert!(
            off.contains("DLSS UPSCALING IS OFF") && !off.contains("THIS CARD"),
            "{off}"
        );
        let mut missing = facts(false, false, false, false);
        missing.no_dlss = Some(super::super::NoDlss::FilesMissing);
        missing.files_missing = true;
        let missing = lines(missing, false, false);
        assert!(
            missing.contains("FILES NOT FOUND") && !missing.contains("THIS CARD"),
            "{missing}"
        );
        // Nothing asked: nothing said.
        let mut quiet = facts(true, true, true, false);
        (quiet.dlss_fg_asked, quiet.fsr_asked) = (false, false);
        assert!(notice_of(&quiet, false, false).is_empty());
    }

    /// The notice and the panel name the versions FidelityFX runs, and say
    /// in one line why something is not FSR 4.
    #[test]
    fn the_texts_name_the_fsr_versions_that_run() {
        let fits = |lines: &[String]| {
            for l in lines {
                assert!(l.len() <= 52, "{l}");
                assert!(
                    l.bytes().all(|c| c.is_ascii_uppercase()
                        || c.is_ascii_digit()
                        || b" .,:()/->+!?_=*".contains(&c)),
                    "{l}"
                );
            }
        };
        assert_eq!(shown_version("4.1.2").as_deref(), Some("4.1.2"));
        assert_eq!(shown_version("FSR 4.1.2 *").as_deref(), Some("4.1.2*"));
        assert_eq!(shown_version(" 3.1.6 ").as_deref(), Some("3.1.6"));
        assert_eq!(shown_version("unknown"), None);
        assert!(is_ml("4.0.2") && is_ml("FSR 4.1.2 *") && !is_ml("3.1.7") && !is_ml("x"));
        assert!(radeon_rx_9000("AMD Radeon RX 9060 XT"));
        assert!(radeon_rx_9000("AMD Radeon(TM) RX 9070"));
        for other in [
            "AMD Radeon RX 6700 XT",
            "AMD Radeon RX 7900 XTX",
            "NVIDIA GeForce RTX 9000",
            "RX 960",
        ] {
            assert!(!radeon_rx_9000(other), "{other}");
        }
        // The maintainer's RX 9060 XT (its logs: 4.1.2 upscaling, 3.1.6 generation).
        let rx9000 = notice_lines(
            true,
            Some("4.1.2"),
            Some("3.1.6"),
            false,
            "AMD Radeon RX 9060 XT",
        );
        fits(&rx9000);
        assert_eq!(
            rx9000,
            [
                "FRAME GEN: AMD FSR 3.1.6 (CHOSEN IN F1), 2X AT MOST",
                "UPSCALING: AMD FSR 4.1.2 (ML), NO DLSS REQUIRED",
                "FSR 4 UPSCALES. ITS ML FRAME GEN IS NOT ON YET",
            ]
        );
        // An RX 6000/7000 the upscaler DLL gives FSR 4 on: ML frame generation is not for it.
        let rx6000 = notice_lines(
            true,
            Some("4.1.2"),
            Some("3.1.6"),
            false,
            "AMD Radeon RX 6700 XT",
        );
        fits(&rx6000);
        assert_eq!(rx6000[1], "UPSCALING: AMD FSR 4.1.2 (ML), NO DLSS REQUIRED");
        assert_eq!(
            rx6000[2],
            "FSR 4 UPSCALES. ITS ML FRAME GEN NEEDS AN RX 9000"
        );
        // A card or driver FidelityFX gives FSR 3.1 on: said, with why.
        let old = notice_lines(
            true,
            Some("3.1.5"),
            Some("3.1.6"),
            false,
            "AMD Radeon RX 580",
        );
        fits(&old);
        assert_eq!(old[1], "UPSCALING: AMD FSR 3.1.5, NO DLSS REQUIRED");
        assert_eq!(old[2], "NO FSR 4 FROM THIS CARD OR DRIVER (RX 6000 AND UP)");
        // Both FSR 4 (`VICTORY_FG_ML=1` on an RX 9000), the driver's upscaler: nothing to explain.
        let ml = notice_lines(
            true,
            Some("FSR 4.1.2 *"),
            Some("4.0.2"),
            false,
            "AMD Radeon RX 9070 XT",
        );
        fits(&ml);
        assert_eq!(
            ml,
            [
                "FRAME GEN: AMD FSR 4.0.2 (ML), 2X AT MOST",
                "UPSCALING: AMD FSR 4.1.2* (ML), NO DLSS REQUIRED",
            ]
        );
        // FidelityFX gave no names: the texts as before, and no guess at a reason.
        let unknown = notice_lines(true, None, None, false, "AMD Radeon RX 6700 XT");
        assert_eq!(
            unknown,
            [
                "FRAME GEN: AMD FSR 3 (CHOSEN IN F1), 2X AT MOST",
                "UPSCALING: AMD PC FSR, NO DLSS REQUIRED",
            ]
        );
        // Instead of DLSS Frame Generation, with DLSS upscaling (no PC upscaler).
        let nvidia = notice_lines(false, None, Some("3.1.6"), true, "NVIDIA GeForce RTX 3080");
        fits(&nvidia);
        assert_eq!(
            nvidia,
            [
                "USING AMD FSR 3.1.6 FRAME GEN INSTEAD: 2X AT MOST",
                "FSR 3 FRAME GEN NEEDS DLSS UPSCALING (ON)",
            ]
        );
        // The panel's line: 40 columns.
        for (line, want) in [
            (
                versions_text(true, Some("4.1.2"), true, Some("3.1.6")),
                "UPSCALE FSR 4.1.2  FRAME GEN FSR 3.1.6",
            ),
            (
                versions_text(true, Some("FSR 4.1.2 *"), true, Some("4.0.2")),
                "UPSCALE FSR 4.1.2*  FRAME GEN FSR 4.0.2",
            ),
            (
                versions_text(true, Some("3.1.5"), false, None),
                "UPSCALE FSR 3.1.5  NO FSR FRAME GEN",
            ),
            (
                versions_text(true, None, true, None),
                "UPSCALE FSR ?  FRAME GEN FSR 3",
            ),
            (
                versions_text(false, None, true, Some("3.1.6")),
                "FRAME GEN FSR 3.1.6",
            ),
            (
                versions_text(false, None, false, None),
                "NO PC FSR (THE GAME UPSCALES)",
            ),
        ] {
            assert_eq!(line, want);
            assert!(line.len() <= 40, "{line}");
        }
    }

    /// `VICTORY_FSR_PROVIDER`: FidelityFX picks unless `3` or `newest`.
    #[test]
    fn the_swap_chain_provider_is_fidelityfx_s_pick_unless_asked() {
        assert_eq!(swap_chain_provider_asked(None), SwapChainProvider::Auto);
        assert_eq!(
            swap_chain_provider_asked(Some("analytical")),
            SwapChainProvider::Analytical
        );
        assert_eq!(
            swap_chain_provider_asked(Some("3")),
            SwapChainProvider::Analytical
        );
        assert_eq!(swap_chain_provider_asked(Some("")), SwapChainProvider::Auto);
        assert_eq!(
            swap_chain_provider_asked(Some(" Auto ")),
            SwapChainProvider::Auto
        );
        assert_eq!(
            swap_chain_provider_asked(Some("newest")),
            SwapChainProvider::Newest
        );
        assert_eq!(version_of("4.0.0"), Some((4, 0, 0)));
        assert_eq!(version_of("3.1.7"), Some((3, 1, 7)));
        assert_eq!(version_of("4.1"), Some((4, 1, 0)));
        assert_eq!(version_of("none"), None);
        let list = vec![
            (1, "3.1.7".to_owned()),
            (2, "4.0.0".to_owned()),
            (3, "3.1.10".to_owned()),
            (4, "odd".to_owned()),
        ];
        assert_eq!(newest(&list).map(|p| p.0), Some(2));
        assert_eq!(newest(&list[..1]).map(|p| p.0), Some(1));
        assert!(newest(&[]).is_none());
    }

    /// Only samples of adjacent present ids are compared (VIctory-NVIDIA #3913).
    #[test]
    fn the_cadence_counts_gaps_between_adjacent_presents() {
        let mut c = Cadence::default();
        for s in [
            Some((10, 100)),
            Some((11, 101)),
            Some((11, 101)),
            Some((12, 104)),
            Some((15, 110)),
            None,
            Some((16, 116)),
            Some((17, 122)),
        ] {
            c.note(s);
        }
        let text = c.line();
        assert!(
            text.contains("7 samples (1 without statistics, 1 repeated), 3 with the present after the last one, 2 of them over 2 refreshes after it, the longest 6 refreshes"),
            "{text}"
        );
        // Counted again; the last sample is kept.
        c.note(Some((18, 123)));
        assert!(
            c.line()
                .contains("1 samples (0 without statistics, 0 repeated), 1 with")
        );
    }

    #[test]
    fn presented_rates_must_be_plausible() {
        // 2x: 17 real frames, 34 presented over a second.
        assert_eq!(presented_rate(100, 134, 17, 2, 1.0), Some(34.0));
        // The count wraps.
        assert_eq!(presented_rate(u32::MAX - 9, 25, 17, 2, 1.0), Some(35.0));
        // A frame's worth of slack either way (the presenter runs behind).
        assert_eq!(presented_rate(0, 36, 17, 2, 1.0), Some(36.0));
        assert_eq!(presented_rate(0, 15, 17, 2, 1.0), Some(15.0));
        // Implausible: more than the multiplier allows, far fewer, none rendered.
        assert_eq!(presented_rate(0, 40, 17, 2, 1.0), None);
        assert_eq!(presented_rate(0, 10, 17, 2, 1.0), None);
        assert_eq!(presented_rate(0, 34, 0, 2, 1.0), None);
        assert_eq!(presented_rate(0, 34, 17, 2, 0.0), None);
    }

    #[test]
    fn estimates_follow_the_share_generated() {
        assert_eq!(estimated_rate(17.0, 1.0, 2), 34.0);
        assert_eq!(estimated_rate(17.0, 0.5, 2), 25.5);
        assert_eq!(estimated_rate(17.0, 0.0, 2), 17.0);
        assert_eq!(estimated_rate(10.0, 2.0, 2), 20.0);
    }

    #[test]
    fn the_multiplier_is_what_the_swap_chain_asks() {
        // Nothing dispatched yet, or SDK 2.4.0's one frame: 2x.
        assert_eq!(multiplier_of(0), 2);
        assert_eq!(multiplier_of(1), 2);
        // Should a swap chain ever ask for more, it is shown (outputs[4] at most).
        assert_eq!(multiplier_of(3), 4);
        assert_eq!(multiplier_of(9), 5);
    }

    #[test]
    fn states_and_formats() {
        assert_eq!(ffx_state(0), STATE_COMMON);
        assert_eq!(ffx_state(0x8), STATE_UNORDERED_ACCESS);
        assert_eq!(ffx_state(0xC0), STATE_COMPUTE_READ | STATE_PIXEL_READ);
        assert_eq!(ffx_state(0x20), STATE_DEPTH_ATTACHMENT);
        assert_eq!(surface_format(DXGI_FORMAT_R8G8B8A8_UNORM), 10);
        assert_eq!(surface_format(DXGI_FORMAT_R10G10B10A2_UNORM), 17);
        assert_eq!(surface_format(DXGI_FORMAT_R32_TYPELESS), 37);
    }
}
