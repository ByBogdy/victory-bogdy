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
            0x55
        } else {
            linear(self.min) << 4 | linear(self.mag) << 2 | u32::from(self.mip == 2)
        };
        D3D12_SAMPLER_DESC {
            Filter: D3D12_FILTER((reduction << 7 | filter) as i32),
            AddressU: D3D12_TEXTURE_ADDRESS_MODE(self.address[0] as i32),
            AddressV: D3D12_TEXTURE_ADDRESS_MODE(self.address[1] as i32),
            AddressW: D3D12_TEXTURE_ADDRESS_MODE(self.address[2] as i32),
            MipLODBias: self.bias,
            MaxAnisotropy: raised_anisotropy(
                reduction << 7 | filter,
                if aniso {
                    self.anisotropy.clamp(1, 16)
                } else {
                    1
                },
            ),
            ComparisonFunc: D3D12_COMPARISON_FUNC(self.compare.max(1) as i32),
            BorderColor: self.border,
            MinLOD: self.min_lod,
            // Without a mip filter the console samples mip 0 only.
            MaxLOD: if self.mip == 0 {
                self.min_lod
            } else {
                self.max_lod
            },
        }
    }
}

/// `BOGDY_ANISOTROPY` (or the settings file's `anisotropy`; VIctory Bogdy's
/// `VICTORY_ANISOTROPY` rule, beta16B on): a sampler descriptor the title
/// made anisotropic, and plain (not comparison, minimum or maximum),
/// filters with at least N (2 to 16). Unset or empty: 16; `title`, `off`,
/// `0` or another value: the title's own (4x, 2x and 8x were seen). Point,
/// linear and shadow samplers are never changed. Read once, at the first
/// sampler made. Immediate (static) samplers of the root signatures are
/// not changed here (`crate::pipeline`).
pub(crate) fn raised_anisotropy(filter: u32, anisotropy: u32) -> u32 {
    static AT_LEAST: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    let at_least = *AT_LEAST.get_or_init(|| {
        let at_least = anisotropy_asked(bogdy_core::switches::var("BOGDY_ANISOTROPY").as_deref());
        tracing::info!(
            at_least,
            "samplers: anisotropic sampler descriptors filter with at least this (0: the title's own; BOGDY_ANISOTROPY)"
        );
        at_least
    });
    raised(filter, anisotropy, at_least)
}

/// [`raised_anisotropy`]'s default (VIctory Bogdy beta16: sharper, no FPS lost).
const ANISOTROPY_DEFAULT: u32 = 16;

/// [`raised_anisotropy`]'s least anisotropy from the switch's text (0: the title's own).
fn anisotropy_asked(text: Option<&str>) -> u32 {
    let text = text.map_or("", str::trim);
    if text.is_empty() {
        return ANISOTROPY_DEFAULT;
    }
    text.trim_end_matches(['x', 'X'])
        .parse::<u32>()
        .ok()
        .filter(|n| (2..=16).contains(n))
        .unwrap_or(0)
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

/// The console's sampler description (27 words): flags, magnification,
/// minification, mip and depth filters, filter mode, three address modes,
/// minimum and maximum LOD, LOD bias, secondary bias, anisotropy, its bias
/// and threshold, comparison, border color, then tuning words.
pub(crate) fn console(words: &[u32; 27]) -> D3D12_SAMPLER_DESC {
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

    #[test]
    fn anisotropy_defaults_to_16_and_title_restores() {
        assert_eq!(anisotropy_asked(None), 16);
        assert_eq!(anisotropy_asked(Some("")), 16);
        assert_eq!(anisotropy_asked(Some(" 8 ")), 8);
        assert_eq!(anisotropy_asked(Some("16x")), 16);
        for title in ["title", "off", "0", "1", "17", "x"] {
            assert_eq!(anisotropy_asked(Some(title)), 0, "{title:?}");
        }
    }
}
