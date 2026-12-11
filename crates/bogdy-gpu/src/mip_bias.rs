//! `BOGDY_SAMPLER_MIP_BIAS`: an opt-in texture level bias added to the
//! samplers the title makes, off by default. Unset, empty or unreadable:
//! the title's own bias, the descriptor untouched. (The title's own
//! `manual_mip_bias` setting, `BOGDY_MIP_BIAS`, is another thing: it is
//! written into the title, which puts it in its samplers; this one stacks
//! on top of whatever the title wrote.)
//!
//! - `auto`: the DLSS programming guide's advice, the title's bias plus
//!   `log2(render width / display width) - 1`, only while an upscaler (FSR
//!   or DLSS through the title's upscaler) is active, else nothing. At 720,
//!   1080, 1440 to 2160: -2.585, -2.0, -1.585.
//! - `auto-soft`: `log2(ratio)` only (FSR's and XeSS's formula).
//! - a number (`-1.5`, `0.5`): that offset.
//!
//! Kept as the title made them: comparison samplers, minimum and maximum
//! reduction samplers, samplers whose level range is flat, and point
//! samplers. Samplers made before the first upscaler dispatch get no offset
//! until made again; static samplers are not touched.
//!
//! After the larp project's automatic upscaler mip bias (`LARP_MIP_BIAS`,
//! GPL-3.0).

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};

use windows::Win32::Graphics::Direct3D12::{
    D3D12_COMPARISON_FUNC_NEVER, D3D12_MIP_LOD_BIAS_MAX, D3D12_MIP_LOD_BIAS_MIN, D3D12_SAMPLER_DESC,
};

/// The switch.
const SWITCH: &str = "BOGDY_SAMPLER_MIP_BIAS";

/// The most an offset can be (the D3D12 range's size).
const MAX_OFFSET: f32 = 16.0;

/// The scene's width over the display's while an upscaler is active, as f32
/// bits (`0`: off or not known yet). Set by `crate::dlss`.
static RENDER_RATIO: AtomicU32 = AtomicU32::new(0);

#[derive(Debug, Clone, Copy, PartialEq)]
enum Mode {
    Off,
    Auto,
    AutoSoft,
    Offset(f32),
}

/// The mode a value names; anything unreadable is off.
fn parse(value: &str) -> Mode {
    let value = value.trim();
    if value.eq_ignore_ascii_case("auto") {
        return Mode::Auto;
    }
    if value.eq_ignore_ascii_case("auto-soft") {
        return Mode::AutoSoft;
    }
    match value.parse::<f32>() {
        Ok(v) if v.is_finite() && v != 0.0 => Mode::Offset(v.clamp(-MAX_OFFSET, MAX_OFFSET)),
        _ => Mode::Off,
    }
}

fn mode() -> Mode {
    static MODE: OnceLock<Mode> = OnceLock::new();
    *MODE.get_or_init(|| {
        let mode = bogdy_core::switches::var(SWITCH).map_or(Mode::Off, |v| parse(&v));
        if mode != Mode::Off {
            tracing::info!(?mode, "textures: samplers' level bias offset ({SWITCH})");
        }
        mode
    })
}

/// The render-to-display width ratio while an upscaler is active (`None`:
/// off). Nothing is stored while the switch is off.
pub(crate) fn set_scale(ratio: Option<f32>) {
    if mode() == Mode::Off {
        return;
    }
    let bits = ratio
        .filter(|r| r.is_finite() && *r > 0.0)
        .map_or(0, f32::to_bits);
    RENDER_RATIO.store(bits, Relaxed);
}

fn render_ratio() -> Option<f32> {
    let bits = RENDER_RATIO.load(Relaxed);
    (bits != 0).then(|| f32::from_bits(bits))
}

/// The offset to add for `mode` at the scene's width over the display's
/// (`None`: upscaler off). Always finite.
fn offset(mode: Mode, ratio: Option<f32>) -> f32 {
    let log = ratio.filter(|r| r.is_finite() && *r > 0.0).map(f32::log2);
    let v = match mode {
        Mode::Off => 0.0,
        Mode::Auto => log.map_or(0.0, |l| l - 1.0),
        Mode::AutoSoft => log.unwrap_or(0.0),
        Mode::Offset(v) => v,
    };
    if v.is_finite() {
        v.clamp(-MAX_OFFSET, MAX_OFFSET)
    } else {
        0.0
    }
}

/// `desc` with `offset` added to its bias, or as it was when it is one of
/// the kinds kept. True if changed.
fn apply(mut desc: D3D12_SAMPLER_DESC, offset: f32) -> (D3D12_SAMPLER_DESC, bool) {
    let filter = desc.Filter.0;
    let reduction = (filter >> 7) & 3;
    let kept = reduction != 0
        || desc.ComparisonFunc != D3D12_COMPARISON_FUNC_NEVER
        || desc.MinLOD >= desc.MaxLOD
        || (filter & 0x40 == 0 && filter & 0x14 == 0);
    if kept || offset == 0.0 {
        return (desc, false);
    }
    let bias = if desc.MipLODBias.is_nan() {
        0.0
    } else {
        desc.MipLODBias
    };
    let new = (bias + offset).clamp(D3D12_MIP_LOD_BIAS_MIN, D3D12_MIP_LOD_BIAS_MAX);
    let changed = new != desc.MipLODBias;
    desc.MipLODBias = new;
    (desc, changed)
}

/// The sampler the title made, with the switch's offset on its bias. Off
/// (the default): `desc` as it came.
pub(crate) fn adjust(desc: D3D12_SAMPLER_DESC) -> D3D12_SAMPLER_DESC {
    let mode = mode();
    if mode == Mode::Off {
        return desc;
    }
    let ratio = render_ratio();
    let (out, changed) = apply(desc, offset(mode, ratio));
    static SAID: AtomicBool = AtomicBool::new(false);
    if changed && !SAID.swap(true, Relaxed) {
        tracing::info!(
            "textures: a sampler's level bias {:+.3} made {:+.3} ({SWITCH}; render/display {}; said once)",
            desc.MipLODBias,
            out.MipLODBias,
            ratio.map_or_else(|| "n/a, upscaler off".to_owned(), |r| format!("{r:.3}"))
        );
    }
    out
}

/// `BOGDY_AMD_STATIC_SAMPLER_BIAS=1` (off by default, AMD cards only): the static
/// (immediate) samplers of the root signatures, which `adjust` never reaches and
/// which carry nearly all of the title's texture sampling, get the level bias of
/// `BOGDY_MIP_BIAS` (a number; else `BOGDY_SAMPLER_MIP_BIAS` when that is a number)
/// and the anisotropy floor of `BOGDY_ANISOTROPY`. Only plain trilinear or
/// anisotropic filters change (never comparison, reduction, point or flat-range
/// samplers). The root signature's bytes name the cached pipeline blobs, so only
/// the pipelines with a changed sampler are rebuilt, and only while this is on.
const STATIC_SWITCH: &str = "BOGDY_AMD_STATIC_SAMPLER_BIAS";

/// The offset for static samplers, `None` while off.
fn static_offset() -> Option<f32> {
    static OFFSET: OnceLock<Option<f32>> = OnceLock::new();
    *OFFSET.get_or_init(|| {
        let on = bogdy_core::switches::var(STATIC_SWITCH).is_some_and(|v| v.trim() == "1");
        if !on {
            return None;
        }
        let number = |name: &str| match bogdy_core::switches::var(name).map(|v| parse(&v)) {
            Some(Mode::Offset(v)) => Some(v),
            _ => None,
        };
        let offset = number("BOGDY_MIP_BIAS").or_else(|| number(SWITCH)).unwrap_or(0.0);
        tracing::info!(
            offset,
            "textures: static samplers get the level bias offset and the anisotropy floor, AMD only ({STATIC_SWITCH}; bias from BOGDY_MIP_BIAS or {SWITCH})"
        );
        Some(offset)
    })
}

/// `BOGDY_AMD_TREE_SAMPLER_BIAS=<number>` (V2.1 trees, off by default, AMD
/// cards only): the level bias (and the `BOGDY_ANISOTROPY` floor) of
/// [`BOGDY_AMD_STATIC_SAMPLER_BIAS`](STATIC_SWITCH) for the static samplers of
/// the root signatures of the TREE pipelines alone, those with a shader whose
/// hash is in [`TREE_SHADERS`] (the tree imposters' pixel programs, hashes as
/// the title's other forks give them: Northstar-AMD's notes, "Distant trees
/// and shadows") or in `BOGDY_AMD_TREE_SAMPLER_HASHES=hash,hash` (16 hex
/// digits each, added). The whole-title switch rebuilds every pipeline (tens of
/// thousands, 5-8 s each); this one only the few that draw trees, so it can
/// be tried without that wait. A pipeline that matches is said in the log
/// (`textures: tree sampler bias`): no line = the hashes are not in this build.
/// Beats the whole-title switch where both apply.
const TREE_SWITCH: &str = "BOGDY_AMD_TREE_SAMPLER_BIAS";
const TREE_HASHES_SWITCH: &str = "BOGDY_AMD_TREE_SAMPLER_HASHES";

/// Pixel programs of the tree imposters (`PS_OctaVsplit` and its variants).
const TREE_SHADERS: [&str; 4] = ["659fe9cae59dbd88", "4a399c417a239bc8", "59b1ba494f18c894", "7115e46a79c78f98"];

struct Tree {
    offset: f32,
    hashes: Vec<String>,
}

fn tree() -> Option<&'static Tree> {
    static TREE: OnceLock<Option<Tree>> = OnceLock::new();
    TREE.get_or_init(|| {
        let raw = bogdy_core::switches::var(TREE_SWITCH)?;
        let offset = match parse(&raw) {
            Mode::Offset(v) => v.clamp(-4.0, 4.0),
            _ => {
                tracing::warn!("{TREE_SWITCH}={raw}: not a number other than 0; the tree samplers stay as the title made them");
                return None;
            }
        };
        let mut hashes: Vec<String> = TREE_SHADERS.iter().map(|h| (*h).to_owned()).collect();
        if let Some(extra) = bogdy_core::switches::var(TREE_HASHES_SWITCH) {
            hashes.extend(extra.split([',', ';', ' ']).map(|h| h.trim().to_ascii_lowercase()).filter(|h| h.len() == 16));
        }
        tracing::info!(offset, ?hashes, "textures: static samplers of the tree pipelines get the level bias offset, AMD only ({TREE_SWITCH})");
        Some(Tree { offset, hashes })
    })
    .as_ref()
}

/// The static-sampler offset for a pipeline whose shaders have `hashes`:
/// `Some` only on AMD, with the switch on, when one is a tree shader.
pub(crate) fn tree_pipeline<'a>(is_amd: bool, hashes: impl IntoIterator<Item = &'a str>) -> Option<f32> {
    if !is_amd {
        return None;
    }
    let t = tree()?;
    let mut hit = None;
    for h in hashes {
        if t.hashes.iter().any(|x| x == h) {
            hit = Some(h.to_owned());
            break;
        }
    }
    let hit = hit?;
    static MADE: AtomicU32 = AtomicU32::new(0);
    let n = MADE.fetch_add(1, Relaxed) + 1;
    if n <= 8 || n.is_power_of_two() {
        tracing::info!(shader = %hit, n, offset = t.offset, "textures: tree sampler bias applied to a host pipeline ({TREE_SWITCH})");
    }
    Some(t.offset)
}

/// A static sampler's `(bias, anisotropy)` for a tree pipeline at `offset`
/// ([`tree_pipeline`]); the same rules as the whole-title switch.
pub(crate) fn adjust_static_tree(
    offset: f32,
    filter: u32,
    bias: f32,
    anisotropy: u32,
    comparison: u32,
    min_lod: f32,
    max_lod: f32,
) -> (f32, u32) {
    static_with(offset, filter, bias, anisotropy, comparison, min_lod, max_lod)
}

/// A static sampler's `(bias, anisotropy)` after `BOGDY_AMD_STATIC_SAMPLER_BIAS`;
/// as given while it is off or `is_amd` is false.
pub(crate) fn adjust_static(
    is_amd: bool,
    filter: u32,
    bias: f32,
    anisotropy: u32,
    comparison: u32,
    min_lod: f32,
    max_lod: f32,
) -> (f32, u32) {
    if !is_amd {
        return (bias, anisotropy);
    }
    let Some(offset) = static_offset() else {
        return (bias, anisotropy);
    };
    static_with(offset, filter, bias, anisotropy, comparison, min_lod, max_lod)
}

fn static_with(
    offset: f32,
    filter: u32,
    bias: f32,
    anisotropy: u32,
    comparison: u32,
    min_lod: f32,
    max_lod: f32,
) -> (f32, u32) {
    let desc = D3D12_SAMPLER_DESC {
        Filter: windows::Win32::Graphics::Direct3D12::D3D12_FILTER(filter as i32),
        MipLODBias: bias,
        MaxAnisotropy: anisotropy,
        ComparisonFunc: windows::Win32::Graphics::Direct3D12::D3D12_COMPARISON_FUNC(comparison as i32),
        MinLOD: min_lod,
        MaxLOD: max_lod,
        ..Default::default()
    };
    // NEVER (1) is "no comparison"; apply() keeps any other.
    let (out, _) = apply(desc, offset);
    let aniso = crate::sampler::raised_anisotropy(filter, anisotropy);
    (out.MipLODBias, aniso)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn static_samplers_follow_the_same_rules() {
        // trilinear (0x15), offset -0.5
        assert_eq!(static_with(-0.5, 0x15, 0.0, 1, 1, 0.0, 1000.0).0, -0.5);
        // point (0x00), comparison (LESS = 2) and flat range stay
        assert_eq!(static_with(-0.5, 0x00, 0.0, 1, 1, 0.0, 1000.0).0, 0.0);
        assert_eq!(static_with(-0.5, 0x15, 0.0, 1, 2, 0.0, 1000.0).0, 0.0);
        assert_eq!(static_with(-0.5, 0x15, 0.0, 1, 1, 0.0, 0.0).0, 0.0);
        // not AMD: untouched
        assert_eq!(adjust_static(false, 0x15, 0.25, 1, 1, 0.0, 1000.0), (0.25, 1));
    }

    use windows::Win32::Graphics::Direct3D12::{
        D3D12_COMPARISON_FUNC_LESS, D3D12_FILTER_ANISOTROPIC, D3D12_FILTER_MIN_MAG_MIP_LINEAR,
        D3D12_FILTER_MIN_MAG_MIP_POINT,
    };

    fn sampler(filter: windows::Win32::Graphics::Direct3D12::D3D12_FILTER) -> D3D12_SAMPLER_DESC {
        D3D12_SAMPLER_DESC {
            Filter: filter,
            MaxAnisotropy: 1,
            ComparisonFunc: D3D12_COMPARISON_FUNC_NEVER,
            MinLOD: 0.0,
            MaxLOD: 1000.0,
            ..Default::default()
        }
    }

    #[test]
    fn tree_pipelines_follow_the_static_rules_and_only_on_amd() {
        assert_eq!(adjust_static_tree(-1.0, 0x15, 0.0, 1, 1, 0.0, 1000.0).0, -1.0);
        assert_eq!(adjust_static_tree(-1.0, 0x00, 0.0, 1, 1, 0.0, 1000.0).0, 0.0);
        // The switch is unset in the test run: nothing, AMD or not.
        if std::env::var_os(TREE_SWITCH).is_none() {
            assert_eq!(tree_pipeline(true, ["659fe9cae59dbd88"]), None);
        }
        assert_eq!(tree_pipeline(false, ["659fe9cae59dbd88"]), None);
    }

    #[test]
    fn the_switch_parses() {
        assert_eq!(parse(""), Mode::Off);
        assert_eq!(parse("nonsense"), Mode::Off);
        assert_eq!(parse("NaN"), Mode::Off);
        assert_eq!(parse("0"), Mode::Off);
        assert_eq!(parse(" auto "), Mode::Auto);
        assert_eq!(parse("AUTO-SOFT"), Mode::AutoSoft);
        assert_eq!(parse("-1.5"), Mode::Offset(-1.5));
        assert_eq!(parse("-99"), Mode::Offset(-MAX_OFFSET));
    }

    #[test]
    fn the_offsets_follow_the_guide_and_nothing_without_an_upscaler() {
        let close = |a: f32, b: f32| (a - b).abs() < 1e-3;
        assert!(close(offset(Mode::Auto, Some(720.0 / 1080.0)), -1.585));
        assert!(close(offset(Mode::Auto, Some(1440.0 / 2160.0)), -1.585));
        assert!(close(offset(Mode::AutoSoft, Some(1080.0 / 2160.0)), -1.0));
        assert_eq!(offset(Mode::Auto, None), 0.0);
        assert_eq!(offset(Mode::AutoSoft, None), 0.0);
        assert_eq!(offset(Mode::Off, Some(0.5)), 0.0);
        assert_eq!(offset(Mode::Offset(-0.5), None), -0.5);
    }

    #[test]
    fn only_filtered_samplers_change() {
        let (d, changed) = apply(sampler(D3D12_FILTER_MIN_MAG_MIP_LINEAR), -1.0);
        assert!(changed && d.MipLODBias == -1.0);
        assert!(apply(sampler(D3D12_FILTER_ANISOTROPIC), -1.0).1);
        assert!(!apply(sampler(D3D12_FILTER_MIN_MAG_MIP_POINT), -1.0).1);
        let mut cmp = sampler(D3D12_FILTER_MIN_MAG_MIP_LINEAR);
        cmp.ComparisonFunc = D3D12_COMPARISON_FUNC_LESS;
        assert!(!apply(cmp, -1.0).1);
        let mut flat = sampler(D3D12_FILTER_MIN_MAG_MIP_LINEAR);
        flat.MaxLOD = 0.0;
        assert!(!apply(flat, -1.0).1);
        assert!(!apply(sampler(D3D12_FILTER_MIN_MAG_MIP_LINEAR), 0.0).1);
    }
}
