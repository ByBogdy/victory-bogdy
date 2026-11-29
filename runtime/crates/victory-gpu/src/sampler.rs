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
        // (Reduction 0 only: the other reductions are left as they are.)
        let filter = forced_linear(reduction << 7 | filter) & 0x7f;
        let min_lod = finite_lod(self.min_lod, 0.0);
        // Without a mip filter the console clamps sampling to `min_lod`.
        let max_lod = if self.mip == 0 {
            min_lod
        } else {
            finite_lod(self.max_lod, min_lod).max(min_lod)
        };
        D3D12_SAMPLER_DESC {
            Filter: D3D12_FILTER((reduction << 7 | filter) as i32),
            AddressU: address_mode(self.address[0]),
            AddressV: address_mode(self.address[1]),
            AddressW: address_mode(self.address[2]),
            MipLODBias: if self.bias.is_nan() {
                0.0
            } else {
                self.bias
                    .clamp(D3D12_MIP_LOD_BIAS_MIN, D3D12_MIP_LOD_BIAS_MAX)
            },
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

/// `VICTORY_ANISOTROPY=N` (2..=16, the launcher's `-Anisotropy 16` or the F1 menu): a sampler
/// the title made anisotropic, and plain (not comparison, minimum or maximum), filters with at
/// least N; unset or another value: the title's own (4x, 2x and 8x were seen). Point, linear and
/// shadow samplers are never changed. Costs GPU time only, of which the card has spare.
pub(crate) fn raised_anisotropy(filter: u32, anisotropy: u32) -> u32 {
    static AT_LEAST: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    let at_least = *AT_LEAST.get_or_init(|| {
        std::env::var("VICTORY_ANISOTROPY")
            .ok()
            .and_then(|v| v.trim().parse::<u32>().ok())
            .filter(|n| (2..=16).contains(n))
            .unwrap_or(0)
    });
    raised(filter, anisotropy, at_least)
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

    #[test]
    fn mip_none_clamps_to_min_lod_and_inverted_lod_range_clamps() {
        let mut w = [0u32; 27];
        w[3] = 0; // mip none
        w[9] = 3.0f32.to_bits();
        w[10] = 8.0f32.to_bits();
        let d = console(&w);
        assert_eq!((d.MinLOD, d.MaxLOD), (3.0, 3.0));

        w[9] = f32::NAN.to_bits();
        w[10] = 8.0f32.to_bits();
        let d = console(&w);
        assert_eq!((d.MinLOD, d.MaxLOD), (0.0, 0.0));

        w[9] = f32::INFINITY.to_bits();
        w[10] = 8.0f32.to_bits();
        let d = console(&w);
        assert_eq!((d.MinLOD, d.MaxLOD), (D3D12_FLOAT32_MAX, D3D12_FLOAT32_MAX));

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
