//! Samplers as the host describes them, from the console's sampler
//! description (`CreateSamplerX`), which names the hardware's sampler
//! fields. (Immediate samplers in shader code come decoded with the
//! translation.)

use windows::Win32::Graphics::Direct3D12::*;

/// The fields both forms share.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Fields {
    /// Point 0, bilinear 1, anisotropic point 2, anisotropic bilinear 3.
    mag: u32,
    min: u32,
    /// None 0, point 1, linear 2.
    mip: u32,
    /// Plain 0, minimum 1, maximum 2.
    mode: u32,
    /// Host address modes.
    address: [u32; 3],
    anisotropy: u32,
    /// Host comparison function.
    compare: u32,
    min_lod: f32,
    max_lod: f32,
    bias: f32,
    border: [f32; 4],
}

impl Fields {
    fn host(&self) -> D3D12_SAMPLER_DESC {
        let linear = |f: u32| u32::from(f == 1 || f == 3);
        let aniso = self.mag >= 2 || self.min >= 2;
        // The console compares when the instruction says so, with the
        // sampler's function; the host needs a comparison sampler for that.
        // A sampler given a real test (less ... greater-or-equal) is one;
        // never, always and none are plain samplers.
        const LESS: u32 = 2;
        const GREATER_EQUAL: u32 = 7;
        let compares = (LESS..=GREATER_EQUAL).contains(&self.compare);
        let reduction = match self.mode {
            1 => 2,
            2 => 3,
            _ => u32::from(compares),
        };
        let filter = if aniso {
            aniso_filter(self.mip, aniso_point_mip())
        } else {
            linear(self.min) << 4 | linear(self.mag) << 2 | u32::from(self.mip == 2)
        };
        // (Reduction 0 only: the other reductions are left as they are.)
        let filter = forced_linear(reduction << 7 | filter) & 0x7f;
        let (min_lod, max_lod) = lod_range(self.mip, self.min_lod, self.max_lod, mip_none_base());
        D3D12_SAMPLER_DESC {
            Filter: D3D12_FILTER((reduction << 7 | filter) as i32),
            AddressU: address_mode(self.address[0]),
            AddressV: address_mode(self.address[1]),
            AddressW: address_mode(self.address[2]),
            // (`VICTORY_UPSCALE_LOD_BIAS`: nothing unless set.)
            MipLODBias: upscale_bias(
                reduction << 7 | filter,
                if self.bias.is_nan() {
                    0.0
                } else {
                    self.bias
                        .clamp(D3D12_MIP_LOD_BIAS_MIN, D3D12_MIP_LOD_BIAS_MAX)
                },
            ),
            MaxAnisotropy: raised_anisotropy(
                reduction << 7 | filter,
                if aniso {
                    self.anisotropy.clamp(1, 16)
                } else {
                    1
                },
            ),
            ComparisonFunc: if reduction == 1 {
                D3D12_COMPARISON_FUNC(self.compare as i32)
            } else {
                D3D12_COMPARISON_FUNC_NEVER
            },
            BorderColor: self.border,
            MinLOD: min_lod,
            MaxLOD: max_lod,
        }
    }
}

/// `VICTORY_ANISOTROPY=N` (2..=16, the launcher's `-Anisotropy` or the F1 menu): a sampler
/// the title made anisotropic, and plain (not comparison, minimum or maximum), filters with at
/// least N. Unset or empty (beta16B default): 16; `title`/`off`/`0`/another value: the title's
/// own (4x, 2x and 8x were seen). Point, linear and shadow samplers are never changed. Costs GPU
/// time only, of which the card has spare.
pub(crate) fn raised_anisotropy(filter: u32, anisotropy: u32) -> u32 {
    static AT_LEAST: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    let at_least = *AT_LEAST
        .get_or_init(|| anisotropy_asked(std::env::var("VICTORY_ANISOTROPY").ok().as_deref()));
    raised(filter, anisotropy, at_least)
}

/// [`raised_anisotropy`]'s default (user-tested in beta16: sharper, no FPS lost).
const ANISOTROPY_DEFAULT: u32 = 16;

/// [`raised_anisotropy`]'s least anisotropy from the switch's text (0: the title's own).
fn anisotropy_asked(text: Option<&str>) -> u32 {
    let text = text.map_or("", str::trim);
    if text.is_empty() {
        return ANISOTROPY_DEFAULT;
    }
    text.parse::<u32>()
        .ok()
        .filter(|n| (2..=16).contains(n))
        .unwrap_or(0)
}

/// `VICTORY_FORCE_LINEAR=1` (an experiment, off by default; a picture change): a plain
/// (not comparison, minimum or maximum), not anisotropic `D3D12_FILTER` with point
/// minification or magnification filters linearly there. The mip filter stays the title's.
/// Applied to sampler descriptors and static samplers alike (static samplers change the
/// root signature, so their pipelines are other pipelines: compiled again the first time).
pub(crate) fn forced_linear(filter: u32) -> u32 {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if *ON.get_or_init(|| crate::switch::on("VICTORY_FORCE_LINEAR")) {
        force_linear(filter)
    } else {
        filter
    }
}

/// [`forced_linear`] when on.
fn force_linear(filter: u32) -> u32 {
    /// Reduction (bits 7-8) and anisotropy (bit 6).
    const NOT_PLAIN: u32 = 0x180 | 0x40;
    /// Linear minification (bit 4) and magnification (bit 2).
    const MIN_MAG_LINEAR: u32 = 0x14;
    if filter & NOT_PLAIN != 0 {
        return filter;
    }
    filter | MIN_MAG_LINEAR
}

/// An immediate (static) sampler's LOD bias as D3D12 takes it: the
/// console's signed 6.8 field spans [-32, 31.996], a static sampler's
/// `MipLODBias` must lie in [-16, 15.99] or the root signature is refused
/// (`E_INVALIDARG`: the pipeline is not made); NaN is 0. The same bounds as
/// sampler descriptors ([`console`]). VIctory-NVIDIA PR #2465 (fuzeofficlal,
/// 200e6dbb, GPL-3.0), here beside the descriptors' clamp rather than in
/// victory-shader, so that the translator's fingerprint (and every cached
/// translation) stays as it is.
pub(crate) fn static_bias(bias: f32) -> f32 {
    if bias.is_nan() {
        0.0
    } else {
        bias.clamp(D3D12_MIP_LOD_BIAS_MIN, D3D12_MIP_LOD_BIAS_MAX)
    }
}

/// `VICTORY_UPSCALE_LOD_BIAS=<float>` (off by default; a picture change),
/// only while `VICTORY_RENDER_1080P=1` renders the scene at 1920x1080 for a
/// 2560x1440 output: added to the LOD bias of every plain sampler (not
/// comparison, minimum or maximum) that filters minification or
/// magnification linearly or anisotropically, so that textures are read a
/// little sharper, as upscalers ask of the scene they upscale
/// (log2(1080 / 1440) is about -0.415). Only negative values from -16 on
/// are taken. Applied to sampler descriptors and static samplers alike
/// (static samplers are part of the root signature, whose bytes name the
/// pipeline: they are other pipelines, compiled again the first time, as
/// with `VICTORY_FORCE_LINEAR`).
pub(crate) fn upscale_bias(filter: u32, bias: f32) -> f32 {
    static EXTRA: std::sync::OnceLock<Option<f32>> = std::sync::OnceLock::new();
    let extra = *EXTRA.get_or_init(|| {
        let render_1080p = std::env::var("VICTORY_RENDER_1080P").as_deref() == Ok("1");
        let asked = upscale_bias_asked(
            std::env::var("VICTORY_UPSCALE_LOD_BIAS").ok().as_deref(),
            render_1080p,
        );
        if let Some(extra) = asked {
            tracing::info!(extra, "samplers' LOD bias lowered for the 1080p scene (VICTORY_UPSCALE_LOD_BIAS)");
        } else if std::env::var_os("VICTORY_UPSCALE_LOD_BIAS").is_some() {
            tracing::info!(
                render_1080p,
                "VICTORY_UPSCALE_LOD_BIAS left out: it needs VICTORY_RENDER_1080P=1 and a value from -16 to below 0"
            );
        }
        // (`VICTORY_UPSCALE_LOD_BIAS`, the older switch, wins when it is taken.)
        asked.or_else(fsr_mip_bias)
    });
    note_title_bias(filter, bias);
    extra.map_or(bias, |extra| with_upscale_bias(filter, bias, extra))
}

/// The most negative bias `VICTORY_FSR_MIP_BIAS` adds: past -3 a texture is
/// read eight times sharper than its footprint, which only shimmers.
const FSR_MIP_BIAS_MOST: f32 = -3.0;

/// `VICTORY_FSR_MIP_BIAS` unset (user-tested in beta16: sharper, no FPS lost).
const FSR_MIP_BIAS_DEFAULT: f32 = -0.5;

/// `VICTORY_FSR_MIP_BIAS=auto|off|<value>` (unset or empty, the beta16B
/// default: -0.5, only when the scene is upscaled (scale below 1); `0`/`off`:
/// none; a picture change): the LOD bias AMD's FSR manual asks of the scene an upscaler
/// takes, `log2(render / display) - 1.0` (`auto`: -1.585 for the Series S
/// 1280x720 scene upscaled to 1920x1080, -1.415 for 1920x1080 to
/// 2560x1440, -1.0 at native AA), or a value of its own (from -3 to below
/// 0), added to every plain sampler that filters (the same ones as
/// `VICTORY_UPSCALE_LOD_BIAS`: never point, comparison/shadow, minimum or
/// maximum samplers; a sampler without mips has its LOD range at its base,
/// where the bias changes nothing). `auto` needs the upscaler path
/// (`VICTORY_FSR_PATH=1`, `VICTORY_PC_FSR=1` or `VICTORY_DLSS=1`, at
/// `VICTORY_DLSS_MODE`'s scale) or `VICTORY_RENDER_1080P=1` (3/4); without
/// one it does nothing. Static samplers change root signatures with it, so
/// their pipelines are compiled again the first time (as
/// `VICTORY_FORCE_LINEAR`). The title's own bias is kept and this is added:
/// see the once-said line of the title's biases ([`note_title_bias`]).
fn fsr_mip_bias() -> Option<f32> {
    let text = std::env::var("VICTORY_FSR_MIP_BIAS").unwrap_or_default();
    let on = |name: &str| std::env::var(name).as_deref() == Ok("1");
    let scale = if on("VICTORY_FSR_PATH") || on("VICTORY_PC_FSR") || on("VICTORY_DLSS") {
        Some(
            std::env::var("VICTORY_DLSS_MODE")
                .ok()
                .and_then(|m| crate::streamline::plan::Mode::from_name(&m))
                .unwrap_or(crate::streamline::plan::Mode::Quality)
                .scale(),
        )
    } else if on("VICTORY_RENDER_1080P") {
        Some(0.75)
    } else {
        None
    };
    let asked = fsr_mip_bias_asked(&text, scale);
    match asked {
        Some(extra) => tracing::info!(
            extra,
            ?scale,
            "samplers' LOD bias lowered for the upscaled scene (VICTORY_FSR_MIP_BIAS={text})"
        ),
        None => tracing::info!(
            ?scale,
            "VICTORY_FSR_MIP_BIAS={text} left out: off, not a value from -3 to below 0, or auto without an upscaled scene"
        ),
    }
    asked
}

/// [`fsr_mip_bias`]'s switch from its text, with the scene's scale of the
/// output (`None`: no upscaler).
fn fsr_mip_bias_asked(text: &str, scale: Option<f32>) -> Option<f32> {
    let text = text.trim().to_ascii_lowercase();
    let extra = match text.as_str() {
        // The default: only for a scene the upscaler enlarges.
        "" => {
            scale.filter(|s| s.is_finite() && *s > 0.0 && *s < 1.0)?;
            FSR_MIP_BIAS_DEFAULT
        }
        "0" | "off" | "no" => return None,
        "auto" | "on" | "1" | "amd" => {
            let scale = scale.filter(|s| s.is_finite() && *s > 0.0 && *s <= 1.0)?;
            scale.log2() - 1.0
        }
        _ => text
            .parse::<f32>()
            .ok()
            .filter(|v| v.is_finite() && *v < 0.0)?,
    };
    Some(extra.clamp(FSR_MIP_BIAS_MOST, 0.0)).filter(|v| *v < 0.0)
}

/// Counts of the LOD biases the title gives its plain filtering samplers
/// (negative, zero, positive), and the most negative and most positive
/// (as bits of an order-keeping key), said once after 4,096 samplers: so
/// that a test run shows whether the title already lowers its own bias for
/// its upscaler, and how far `VICTORY_FSR_MIP_BIAS` should go on top
/// (`VICTORY_SAMPLER_WORDS_LOG=0`: not counted).
fn note_title_bias(filter: u32, bias: f32) {
    use std::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};
    static COUNTS: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];
    static TOTAL: AtomicU64 = AtomicU64::new(0);
    static LOW: AtomicU32 = AtomicU32::new(u32::MAX);
    static HIGH: AtomicU32 = AtomicU32::new(0);
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    const NOT_PLAIN: u32 = 0x180;
    const NOT_POINT: u32 = 0x54;
    const SAY_AT: u64 = 4096;
    if filter & NOT_PLAIN != 0 || filter & NOT_POINT == 0 || bias.is_nan() {
        return;
    }
    // Once said, nothing more is counted (the hot path stays one load).
    if TOTAL.load(Relaxed) >= SAY_AT {
        return;
    }
    if !*ON.get_or_init(|| std::env::var_os("VICTORY_SAMPLER_WORDS_LOG").is_none_or(|v| v != "0")) {
        return;
    }
    let i = if bias < 0.0 {
        0
    } else if bias == 0.0 {
        1
    } else {
        2
    };
    let key = order_key(bias);
    LOW.fetch_min(key, Relaxed);
    HIGH.fetch_max(key, Relaxed);
    COUNTS[i].fetch_add(1, Relaxed);
    // (Exactly one caller sees the count reach it.)
    if TOTAL.fetch_add(1, Relaxed) + 1 == SAY_AT {
        let [neg, zero, pos] = COUNTS.each_ref().map(|c| c.load(Relaxed));
        tracing::info!(
            negative = neg,
            zero,
            positive = pos,
            lowest = from_order_key(LOW.load(Relaxed)),
            highest = from_order_key(HIGH.load(Relaxed)),
            "the title's own LOD bias on its first {SAY_AT} plain filtering samplers (before VICTORY_FSR_MIP_BIAS / VICTORY_UPSCALE_LOD_BIAS)"
        );
    }
}

/// An `f32`'s bits as a key whose unsigned order is the floats' order.
fn order_key(v: f32) -> u32 {
    let b = v.to_bits();
    if b >> 31 != 0 { !b } else { b | 1 << 31 }
}

/// [`order_key`] back.
fn from_order_key(k: u32) -> f32 {
    f32::from_bits(if k >> 31 != 0 { k & !(1 << 31) } else { !k })
}

/// [`upscale_bias`]'s switch from its text, with `VICTORY_RENDER_1080P`.
fn upscale_bias_asked(text: Option<&str>, render_1080p: bool) -> Option<f32> {
    let extra = text?.trim().parse::<f32>().ok()?;
    (render_1080p && extra.is_finite() && (-16.0..0.0).contains(&extra)).then_some(extra)
}

/// [`upscale_bias`] when on.
fn with_upscale_bias(filter: u32, bias: f32, extra: f32) -> f32 {
    /// Comparison, minimum and maximum reductions (bits 7-8).
    const NOT_PLAIN: u32 = 0x180;
    /// Linear minification (bit 4), linear magnification (bit 2), anisotropic (bit 6).
    const NOT_POINT: u32 = 0x54;
    if filter & NOT_PLAIN != 0 || filter & NOT_POINT == 0 || bias.is_nan() {
        return bias;
    }
    (bias + extra).clamp(D3D12_MIP_LOD_BIAS_MIN, D3D12_MIP_LOD_BIAS_MAX)
}

/// [`raised_anisotropy`] for a given `at_least` (0: off).
fn raised(filter: u32, anisotropy: u32, at_least: u32) -> u32 {
    /// D3D12_FILTER_ANISOTROPIC and D3D12_FILTER_MIN_MAG_ANISOTROPIC_MIP_POINT, plain reduction.
    const PLAIN_ANISOTROPIC: [u32; 2] = [0x55, 0x54];
    if at_least == 0 || !PLAIN_ANISOTROPIC.contains(&filter) {
        return anisotropy;
    }
    anisotropy.max(at_least).min(16)
}

/// Maps a console address mode (`1..=5`) to host D3D12, falling back to `CLAMP`.
fn address_mode(mode: u32) -> D3D12_TEXTURE_ADDRESS_MODE {
    match mode {
        1..=5 => D3D12_TEXTURE_ADDRESS_MODE(mode as i32),
        _ => D3D12_TEXTURE_ADDRESS_MODE_CLAMP,
    }
}

/// The `D3D12_FILTER` (reduction aside) of an anisotropic console sampler:
/// `D3D12_FILTER_MIN_MAG_ANISOTROPIC_MIP_POINT` (0x54) unless its mips are
/// linear (`mip` 2: 0x55), where the device takes it (`point_mip`:
/// `D3D12_OPTIONS19.AnisoFilterWithPointMipSupported`); else 0x55, the
/// approximation before. Immediate samplers already keep point mips
/// (`StaticSampler::filter_for_host`); descriptors were always given 0x55, so
/// a point-mip anisotropic sampler blended its levels (after upstream's
/// merged #2031, 94c1ead4ed85).
fn aniso_filter(mip: u32, point_mip: bool) -> u32 {
    if mip == 2 || !point_mip { 0x55 } else { 0x54 }
}

/// Whether the host device takes anisotropic filtering with point mips
/// (`D3D12_OPTIONS19`), and `VICTORY_ANISO_POINT_MIP` is not `0`. Without a
/// host device (tests): no.
fn aniso_point_mip() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("VICTORY_ANISO_POINT_MIP").is_none_or(|v| v != "0"))
        // Never opens the device itself (as `samplers::know`): its callers
        // already have one.
        && crate::host::host_made()
            .is_some_and(|h| crate::pipeline::samplers::aniso_point_mip(&h.device))
}

/// A console sampler's LOD range for D3D12: `MaxLOD` never under `MinLOD`
/// (D3D12 needs it; on RDNA2 the minimum wins an inverted range). Without
/// a mip filter (`mip` 0, `SQ_TEX_MIP_FILTER_NONE`) the hardware reads the
/// view's base level whatever `MIN_LOD` and `MAX_LOD` say (`base`: (0, 0),
/// VIctory-NVIDIA PR #3715 by Moon0755, 065e08a2, GPL-3.0, measured on
/// gfx1036 with image_sample_l / _lz / image_get_lod); `!base`: clamped to
/// `min_lod`, as before (`VICTORY_MIP_NONE_BASE=0`).
fn lod_range(mip: u32, min_lod: f32, max_lod: f32, base: bool) -> (f32, f32) {
    if mip == 0 && base {
        return (0.0, 0.0);
    }
    let min_lod = finite_lod(min_lod, 0.0);
    if mip == 0 {
        (min_lod, min_lod)
    } else {
        (min_lod, finite_lod(max_lod, min_lod).max(min_lod))
    }
}

/// [`lod_range`]'s `base`: on unless `VICTORY_MIP_NONE_BASE=0`.
fn mip_none_base() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("VICTORY_MIP_NONE_BASE").is_none_or(|v| v != "0"))
}

/// An immediate (static) sampler's `MaxLOD`: never under its `MinLOD`
/// (#3715's other half, here at the host's side so that the translator and
/// its cache stay as they are; the translator gives (0, 0) without a mip
/// filter already). Same bits whenever the range is not inverted.
pub(crate) fn static_max_lod(min_lod: f32, max_lod: f32) -> f32 {
    if max_lod < min_lod { min_lod } else { max_lod }
}

/// Sanitizes an LOD bound for D3D12, substituting `fallback` for `NaN` and clamping infinities.
fn finite_lod(value: f32, fallback: f32) -> f32 {
    if value.is_nan() {
        fallback
    } else {
        value.clamp(-D3D12_FLOAT32_MAX, D3D12_FLOAT32_MAX)
    }
}

/// The console's sampler description (27 words): flags, magnification,
/// minification, mip and depth filters, filter mode, three address modes,
/// minimum and maximum LOD, LOD bias, secondary bias, anisotropy, its bias
/// and threshold, comparison, border color, then tuning words.
///
/// The flags (0), the depth filter (4), the secondary bias (12), the
/// anisotropy's bias and threshold (14, 15) and the tuning words (21-26) have
/// no field in the host's description: each set of them the title uses is
/// reported once ([`unheld`]).
pub(crate) fn console(words: &[u32; 27]) -> D3D12_SAMPLER_DESC {
    unheld(words);
    let f = |i: usize| f32::from_bits(words[i]);
    Fields {
        mag: words[1],
        min: words[2],
        mip: words[3],
        mode: words[5],
        address: [words[6], words[7], words[8]],
        min_lod: f(9),
        max_lod: f(10),
        bias: f(11),
        anisotropy: words[13],
        compare: words[16],
        border: [f(17), f(18), f(19), f(20)],
    }
    .host()
}

/// Reports, once each, the sets of words of a console sampler description
/// the host's has no field for (see [`console`]); at most 64 sets, so that a
/// picture that differs there is not taken for the title's. From
/// fixafail/VIctory-FixaFail-Fidelity 086d6407 (A3.4k, A3.4i): a log line,
/// nothing else (`VICTORY_SAMPLER_WORDS_LOG=0`: none).
fn unheld(words: &[u32; 27]) {
    use std::sync::Mutex;
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if !*ON.get_or_init(|| std::env::var_os("VICTORY_SAMPLER_WORDS_LOG").is_none_or(|v| v != "0")) {
        return;
    }
    static SEEN: Mutex<Vec<[u32; 12]>> = Mutex::new(Vec::new());
    let set = [
        words[0], words[4], words[12], words[14], words[15], words[16], words[21], words[22],
        words[23], words[24], words[25], words[26],
    ];
    let mut seen = SEEN.lock().unwrap_or_else(|e| e.into_inner());
    if seen.len() >= 64 || seen.contains(&set) {
        return;
    }
    seen.push(set);
    drop(seen);
    tracing::info!(
        flags = format_args!("{:#x}", words[0]),
        depth_filter = words[4],
        second_bias = f32::from_bits(words[12]),
        anisotropy_bias = f32::from_bits(words[14]),
        anisotropy_threshold = f32::from_bits(words[15]),
        compare = words[16],
        never_or_always = matches!(words[16], 1 | 8),
        tuning = ?&words[21..27],
        "a console sampler's words the host's description has no field for (each set once; a never/always compare makes a plain sampler)"
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_plain_anisotropic_samplers_are_raised() {
        // Off: the title's own, whatever the filter.
        assert_eq!(raised(0x55, 4, 0), 4);
        // Plain anisotropic (with and without point mips): at least what is asked, at most 16.
        assert_eq!(raised(0x55, 4, 16), 16);
        assert_eq!(raised(0x54, 2, 16), 16);
        assert_eq!(raised(0x55, 16, 8), 16);
        assert_eq!(raised(0x55, 2, 8), 8);
        // Comparison (shadows), minimum and maximum anisotropic, trilinear and point: unchanged.
        for filter in [0xD5, 0x155, 0x1D5, 0x15, 0x14, 0x00, 0x95] {
            assert_eq!(raised(filter, 1, 16), 1, "{filter:#x}");
            assert_eq!(raised(filter, 4, 16), 4, "{filter:#x}");
        }
    }

    /// Every `D3D12_FILTER`: only plain point minification or magnification becomes linear;
    /// the mip filter, anisotropic, comparison, minimum and maximum filters stay.
    #[test]
    fn force_linear_changes_only_plain_point_min_mag() {
        let bases = [0x00, 0x01, 0x04, 0x05, 0x10, 0x11, 0x14, 0x15, 0x54, 0x55];
        for reduction in [0u32, 1, 2, 3] {
            for base in bases {
                let filter = reduction << 7 | base;
                let want = if reduction == 0 && base & 0x40 == 0 {
                    base | 0x14
                } else {
                    filter
                };
                assert_eq!(force_linear(filter), want, "{filter:#x}");
                // The mip filter is the title's.
                assert_eq!(force_linear(filter) & 1, filter & 1, "{filter:#x}");
            }
        }
        assert_eq!(
            force_linear(0x00),
            0x14,
            "MIN_MAG_MIP_POINT -> MIN_MAG_LINEAR_MIP_POINT"
        );
        assert_eq!(
            force_linear(0x01),
            0x15,
            "MIN_MAG_POINT_MIP_LINEAR -> MIN_MAG_MIP_LINEAR"
        );
        assert_eq!(
            force_linear(0x80),
            0x80,
            "COMPARISON_MIN_MAG_MIP_POINT stays"
        );
        assert_eq!(
            force_linear(0x100),
            0x100,
            "MINIMUM_MIN_MAG_MIP_POINT stays"
        );
        assert_eq!(
            force_linear(0x180),
            0x180,
            "MAXIMUM_MIN_MAG_MIP_POINT stays"
        );
    }

    /// `VICTORY_UPSCALE_LOD_BIAS`: only with the 1080p scene and a value in
    /// [-16, 0); only plain samplers that are not point at min and mag.
    #[test]
    fn upscale_bias_only_for_plain_filtering_samplers_at_1080p() {
        assert_eq!(upscale_bias_asked(Some("-0.5"), true), Some(-0.5));
        assert_eq!(upscale_bias_asked(Some(" -1 "), true), Some(-1.0));
        assert_eq!(upscale_bias_asked(Some("-0.5"), false), None, "1080p off");
        for text in ["0", "0.5", "-17", "x", "NaN", "-inf", ""] {
            assert_eq!(upscale_bias_asked(Some(text), true), None, "{text:?}");
        }
        assert_eq!(upscale_bias_asked(None, true), None);
        // Trilinear, bilinear, anisotropic, linear-min point-mag: lowered.
        for filter in [0x15u32, 0x14, 0x55, 0x54, 0x10, 0x04, 0x11] {
            assert_eq!(with_upscale_bias(filter, 0.5, -0.5), 0.0, "{filter:#x}");
        }
        // Point (any mip filter), comparison, minimum, maximum: unchanged.
        for filter in [0x00u32, 0x01, 0x95, 0xD5, 0x115, 0x1D5, 0x80] {
            assert_eq!(with_upscale_bias(filter, 0.5, -0.5), 0.5, "{filter:#x}");
        }
        // Within D3D12's bounds.
        assert_eq!(with_upscale_bias(0x15, -15.5, -1.0), D3D12_MIP_LOD_BIAS_MIN);
    }

    /// `VICTORY_FSR_MIP_BIAS`: AMD's formula with `auto` and an upscaled
    /// scene, a value of its own from -3 to below 0, nothing otherwise.
    #[test]
    fn fsr_mip_bias_follows_amd_and_stays_bounded() {
        let near = |a: Option<f32>, b: f32| a.is_some_and(|a| (a - b).abs() < 1e-4);
        // Series S: 1280x720 -> 1920x1080 (2/3): log2(2/3) - 1.
        assert!(near(fsr_mip_bias_asked("auto", Some(2.0 / 3.0)), -1.585));
        assert!(near(fsr_mip_bias_asked(" AUTO ", Some(0.75)), -1.415));
        assert!(near(fsr_mip_bias_asked("auto", Some(1.0)), -1.0));
        assert!(near(fsr_mip_bias_asked("auto", Some(0.5)), -2.0));
        // Ultra performance would ask -2.585; deeper ones are cut at -3.
        assert!(near(
            fsr_mip_bias_asked("auto", Some(0.1)),
            FSR_MIP_BIAS_MOST
        ));
        // No upscaler: auto does nothing.
        assert_eq!(fsr_mip_bias_asked("auto", None), None);
        assert_eq!(fsr_mip_bias_asked("auto", Some(1.5)), None);
        // Values.
        assert!(near(fsr_mip_bias_asked("-0.5", None), -0.5));
        assert!(near(fsr_mip_bias_asked("-9", Some(0.5)), FSR_MIP_BIAS_MOST));
        for off in ["0", "off", "OFF", "no", "0.5", "x", "NaN", "-inf"] {
            assert_eq!(fsr_mip_bias_asked(off, Some(2.0 / 3.0)), None, "{off:?}");
        }
        // Unset (beta16B default): -0.5, only for an upscaled scene.
        assert!(near(fsr_mip_bias_asked("", Some(2.0 / 3.0)), -0.5));
        assert!(near(fsr_mip_bias_asked(" ", Some(0.75)), -0.5));
        assert_eq!(fsr_mip_bias_asked("", Some(1.0)), None);
        assert_eq!(fsr_mip_bias_asked("", None), None);
    }

    /// `VICTORY_ANISOTROPY`: 16 unset (beta16B default), the title's own
    /// for `title`/`off`/`0`/unknown values, N for 2..=16.
    #[test]
    fn anisotropy_defaults_to_16_and_title_restores() {
        assert_eq!(anisotropy_asked(None), 16);
        assert_eq!(anisotropy_asked(Some("")), 16);
        assert_eq!(anisotropy_asked(Some(" 8 ")), 8);
        for title in ["title", "off", "0", "1", "17", "x"] {
            assert_eq!(anisotropy_asked(Some(title)), 0, "{title:?}");
        }
    }

    #[test]
    fn order_keys_keep_the_floats_order() {
        let values = [-16.0f32, -1.585, -0.5, -0.0, 0.0, 0.25, 15.99];
        for w in values.windows(2) {
            assert!(order_key(w[0]) <= order_key(w[1]), "{w:?}");
        }
        for v in values {
            assert_eq!(from_order_key(order_key(v)).to_bits(), v.to_bits());
        }
    }

    /// #2465's cases: the console's whole 6.8 range comes into D3D12's.
    #[test]
    fn static_bias_clamps_to_d3d12_bounds() {
        let decoded = |raw: u32| ((raw << 18) as i32 >> 18) as f32 / 256.0;
        for (raw, want) in [
            (0x2000u32, -16.0f32), // -32.0
            (0x2800, -16.0),       // -24.0
            (0x3000, -16.0),       // -16.0
            (0x0080, 0.5),
            (0x0FFD, 4093.0 / 256.0), // 15.988..., inside
            (0x0FFE, 15.99),          // 15.992...
            (0x1800, 15.99),          // +24.0
            (0x1FFF, 15.99),          // +31.996
        ] {
            assert_eq!(static_bias(decoded(raw)), want, "raw {raw:#x}");
        }
        assert_eq!(static_bias(f32::NAN), 0.0);
        // In range: the same bits as before.
        for bias in [-2.0f32, 0.0, 0.5, 15.0, -15.5] {
            assert_eq!(static_bias(bias).to_bits(), bias.to_bits());
        }
    }

    #[test]
    fn console_descriptions_decode() {
        let mut w = [0u32; 27];
        w[1] = 1; // bilinear magnification
        w[2] = 0; // point minification
        w[3] = 2; // linear mips
        w[6..9].copy_from_slice(&[3, 3, 3]);
        w[10] = 1000.0f32.to_bits();
        let d = console(&w);
        assert_eq!(d.Filter.0, 0x5, "min point, mag and mip linear");
        assert_eq!(d.AddressW, D3D12_TEXTURE_ADDRESS_MODE_CLAMP);
        assert_eq!(d.MaxLOD, 1000.0);
        // A less-or-equal test makes a comparison sampler; never does not.
        w[16] = 4;
        assert_eq!(console(&w).Filter.0, 0x85);
        assert_eq!(console(&w).ComparisonFunc, D3D12_COMPARISON_FUNC_LESS_EQUAL);
        w[16] = 1;
        assert_eq!(console(&w).Filter.0, 0x5);
    }

    /// #2031: an anisotropic descriptor sampler keeps point mips where the
    /// device takes it; linear mips, or a device without it: 0x55 as before.
    #[test]
    fn anisotropic_descriptors_keep_point_mips_where_the_device_can() {
        assert_eq!(aniso_filter(1, true), 0x54);
        assert_eq!(aniso_filter(0, true), 0x54);
        assert_eq!(aniso_filter(2, true), 0x55);
        for mip in [0, 1, 2] {
            assert_eq!(aniso_filter(mip, false), 0x55);
        }
        // Raised anisotropy covers both forms.
        assert_eq!(raised(0x54, 2, 16), 16);
    }

    /// #3715: without a mip filter the base level (0, 0), whatever the
    /// sampler's bounds; `VICTORY_MIP_NONE_BASE=0`: clamped to `min_lod`.
    #[test]
    fn mip_none_reads_the_base_level_unless_switched_off() {
        assert_eq!(lod_range(0, 3.0, 8.0, true), (0.0, 0.0));
        assert_eq!(lod_range(0, f32::INFINITY, 8.0, true), (0.0, 0.0));
        assert_eq!(lod_range(0, 3.0, 8.0, false), (3.0, 3.0));
        assert_eq!(lod_range(0, f32::NAN, 8.0, false), (0.0, 0.0));
        assert_eq!(
            lod_range(0, f32::INFINITY, 8.0, false),
            (D3D12_FLOAT32_MAX, D3D12_FLOAT32_MAX)
        );
        // With mips: as before either way.
        for base in [true, false] {
            assert_eq!(lod_range(2, 4.0, 1.0, base), (4.0, 4.0));
            assert_eq!(lod_range(1, 1.0, 6.0, base), (1.0, 6.0));
        }
        // Static samplers: an inverted range keeps its minimum; others the same bits.
        assert_eq!(static_max_lod(2.0, 1.0), 2.0);
        assert_eq!(static_max_lod(1.0, 15.99).to_bits(), 15.99f32.to_bits());
    }

    #[test]
    fn mip_none_clamps_to_min_lod_and_inverted_lod_range_clamps() {
        let mut w = [0u32; 27];
        w[3] = 0; // mip none
        w[9] = 3.0f32.to_bits();
        w[10] = 8.0f32.to_bits();
        let d = console(&w);
        // (The switch's default: the base level.)
        let base = mip_none_base();
        assert_eq!(
            (d.MinLOD, d.MaxLOD),
            if base { (0.0, 0.0) } else { (3.0, 3.0) }
        );

        w[9] = f32::NAN.to_bits();
        w[10] = 8.0f32.to_bits();
        let d = console(&w);
        assert_eq!((d.MinLOD, d.MaxLOD), (0.0, 0.0));

        w[3] = 2; // linear mips
        w[9] = 4.0f32.to_bits();
        w[10] = 1.0f32.to_bits();
        let d = console(&w);
        assert_eq!((d.MinLOD, d.MaxLOD), (4.0, 4.0));

        w[9] = f32::NAN.to_bits();
        w[10] = f32::INFINITY.to_bits();
        let d = console(&w);
        assert_eq!((d.MinLOD, d.MaxLOD), (0.0, D3D12_FLOAT32_MAX));

        w[9] = 2.5f32.to_bits();
        w[10] = f32::NAN.to_bits();
        let d = console(&w);
        assert_eq!((d.MinLOD, d.MaxLOD), (2.5, 2.5));

        w[9] = f32::NEG_INFINITY.to_bits();
        w[10] = f32::NEG_INFINITY.to_bits();
        let d = console(&w);
        assert_eq!(
            (d.MinLOD, d.MaxLOD),
            (-D3D12_FLOAT32_MAX, -D3D12_FLOAT32_MAX)
        );
    }

    #[test]
    fn bias_address_and_comparison_stay_in_host_bounds() {
        let mut w = [0u32; 27];
        w[6..9].copy_from_slice(&[0, 6, 3]);
        w[11] = 24.0f32.to_bits();
        w[16] = 99;
        let d = console(&w);
        assert_eq!(d.MipLODBias, D3D12_MIP_LOD_BIAS_MAX);
        assert_eq!(
            [d.AddressU, d.AddressV, d.AddressW],
            [D3D12_TEXTURE_ADDRESS_MODE_CLAMP; 3]
        );
        assert_eq!(d.ComparisonFunc, D3D12_COMPARISON_FUNC_NEVER);

        w[11] = (-24.0f32).to_bits();
        w[5] = 1; // minimum reduction
        w[16] = 4; // less-or-equal, ignored when reduction != 1
        let d = console(&w);
        assert_eq!(d.MipLODBias, D3D12_MIP_LOD_BIAS_MIN);
        assert_eq!(d.ComparisonFunc, D3D12_COMPARISON_FUNC_NEVER);

        w[11] = f32::NAN.to_bits();
        w[5] = 0; // plain mode, reduction == 1 from compare == 4
        w[6..9].copy_from_slice(&[1, 4, 5]);
        w[16] = 4;
        let d = console(&w);
        assert_eq!(d.MipLODBias, 0.0);
        assert_eq!(
            [d.AddressU, d.AddressV, d.AddressW],
            [
                D3D12_TEXTURE_ADDRESS_MODE_WRAP,
                D3D12_TEXTURE_ADDRESS_MODE_BORDER,
                D3D12_TEXTURE_ADDRESS_MODE_MIRROR_ONCE,
            ]
        );
        assert_eq!(d.ComparisonFunc, D3D12_COMPARISON_FUNC_LESS_EQUAL);
    }
}
