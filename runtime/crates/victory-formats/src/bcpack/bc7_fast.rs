//! Reconstructs BC7 using packed indices and precomputed control-word layouts.
//!
//! From elaboratecl/VIctory-AMD-4K 88b714c2 (`bcpack/bc7_fast.rs`). The
//! packing extracts bit fields with PEXT there; PEXT is microcoded on AMD
//! before Zen 3 (family 17h: Zen, Zen+, Zen 2 - the Ryzen 3000 this port is
//! tested on), so [`pext_runs`] does the same extraction one run of mask
//! bits at a time with shifts, and the PEXT instruction is used only where
//! [`fast_pext`] says it is fast.

use std::arch::x86_64::*;

use super::{
    ANCHOR2, ANCHOR3A, ANCHOR3B, BC7_INDEX, Bc7Ep, Bc7Ix, Bits, Error, HISTORY, bc7_precision,
    pbits, pick, references, rotation,
};

// Indices in the history are left-aligned in 4-bit fields, one per pixel.
const INDEX_HIGH: u64 = 0x8888_8888_8888_8888;

#[derive(Clone, Copy, Default)]
pub(super) struct History {
    ep: Bc7Ep,
    ix: [u64; 2],
}

impl History {
    pub(super) fn from_dictionary(&(ep, ix): &(Bc7Ep, Bc7Ix)) -> Self {
        let ix = std::array::from_fn(|set| {
            let width = ix.bits[set];
            if !(1..=16).contains(&width) {
                return 0;
            }
            ix.ix[set].iter().enumerate().fold(0, |packed, (p, &v)| {
                let index = (v as u16) << (16 - width) >> 12;
                packed | u64::from(index) << (4 * p)
            })
        });
        Self { ep, ix }
    }
}

pub(super) struct Control {
    ctrl: u16,
    subsets: usize,
    order: [usize; 4],
    scale: [u16; 8],
    mask: [u16; 8],
    fields: [u64; 4],
    field_bits: [u32; 4],
    pbit_mask: u64,
    pbit_count: u32,
    prefix: Bits,
    index_order: [usize; 2],
    index_bits: [u8; 2],
    index_masks: [u64; 2],
    index_live: [u64; 2],
}

impl Control {
    pub(super) fn new(ctrl: u16) -> Self {
        let mode = ctrl & 7;
        let subsets = usize::from((ctrl & 0xff) >> 6);
        let part = usize::from(ctrl >> 8 & 63);
        let rot = rotation(ctrl);
        let prec = bc7_precision(ctrl);
        let scale = std::array::from_fn(|k| {
            let p = prec[k / 2];
            if p == 0 { 0 } else { 1 << (16 - p) }
        });
        let mask = scale.map(|s: u16| s.wrapping_neg());
        let mut order = [0, 1, 2, 3];
        if rot != 0 {
            order.swap(3, rot - 1);
        }
        let fields = std::array::from_fn(|ch| {
            let p = mask[ch * 2];
            let p = p & !if ch == 0 && pbits(mode) { scale[0] } else { 0 };
            let mut value = u64::from(p).wrapping_mul(0x0001_0001_0001_0001);
            if subsets <= 1 {
                value &= if subsets == 1 { 0xffff_ffff } else { 0 };
            }
            value
        });
        let field_bits = fields.map(u64::count_ones);
        let pbit_pattern = match mode {
            1 => 0x0000_0001_0000_0001,
            m if pbits(m) => 0x0001_0001_0001_0001,
            _ => 0,
        };
        let pbit_mask = pbit_pattern * u64::from(scale[0]);
        let pbit_mask = pbit_mask
            & match subsets {
                0 => 0,
                1 => 0xffff_ffff,
                _ => u64::MAX,
            };
        let pbit_count = pbit_mask.count_ones();

        let mut prefix = Bits::default();
        prefix.put(1 << mode, u32::from(mode) + 1);
        match mode {
            0 => prefix.put(part as u64, 4),
            1 | 2 | 3 | 7 => prefix.put(part as u64, 6),
            4 => {
                prefix.put(rot as u64, 2);
                prefix.put(u64::from(ctrl >> 5 & 1), 1);
            }
            5 => prefix.put(rot as u64, 2),
            _ => {}
        }
        let anchors = 8 | match subsets {
            2 => 8u64 << (4 * ANCHOR2[part]),
            3 => (8u64 << (4 * ANCHOR3A[part])) | (8u64 << (4 * ANCHOR3B[part])),
            _ => 0,
        };
        let index_order = if mode == 4 { [1, 0] } else { [0, 1] };
        let index_bits = BC7_INDEX[usize::from(mode)];
        let index_live = index_bits.map(|bits| ((15 << (4 - bits)) & 15) * 0x1111_1111_1111_1111);
        let index_masks = index_live.map(|mask| mask & !anchors);
        Self {
            ctrl,
            subsets,
            order,
            scale,
            mask,
            fields,
            field_bits,
            pbit_mask,
            pbit_count,
            prefix,
            index_order,
            index_bits,
            index_masks,
            index_live,
        }
    }
}

const INDEX_RESIDUAL: [[[u8; 256]; 2]; 3] = {
    let mut table = [[[0; 256]; 2]; 3];
    let mut i = 0;
    while i < 256 {
        let mut even = 0u8;
        let mut odd = 0u8;
        let mut b = 0;
        while b < 4 {
            even |= ((i >> (2 * b) & 1) << b) as u8;
            odd |= ((i >> (2 * b + 1) & 1) << b) as u8;
            b += 1;
        }
        let even = (even >> 1) ^ (even & 1).wrapping_neg();
        let odd = (odd >> 1) ^ (odd & 1).wrapping_neg();
        let mut bits = 0;
        while bits < 3 {
            let a = (even << (2 - bits)) & 15;
            let b = (odd << (2 - bits)) & 15;
            table[bits][0][i] = a | (b << 4);
            table[bits][1][i] = b | (a << 4);
            bits += 1;
        }
        i += 1;
    }
    table
};

fn indices(s: &[u8; 32], set: usize, bits: u8, base: u64, live: u64) -> u64 {
    let order = if set == 0 {
        [22, 23, 24, 25, 26, 27, 28, 29]
    } else {
        [12, 13, 14, 15, 16, 17, 20, 21]
    };
    let t = &INDEX_RESIDUAL[usize::from(bits - 2)];
    let residual = u64::from_le_bytes(std::array::from_fn(|p| {
        t[usize::from(p < 6)][usize::from(s[order[p]])]
    }));
    // Each carry from the low three bits stays within its original field.
    let sum = ((base & !INDEX_HIGH) + (residual & !INDEX_HIGH)) ^ ((base ^ residual) & INDEX_HIGH);
    sum & live
}

#[inline]
fn row_bits(row: [u16; 8]) -> __m128i {
    // SAFETY: both types are 16 bytes and all bit patterns are valid.
    unsafe { std::mem::transmute(row) }
}

/// Whether this CPU has a fast PEXT: BMI2, and not an AMD CPU of family 17h
/// or below (Zen 1/Zen+/Zen 2 run PEXT/PDEP in microcode). Hygon (also
/// family 18h, a Zen 1 derivative) counts as slow too.
pub(super) fn fast_pext() -> bool {
    static FAST: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *FAST.get_or_init(|| {
        if !std::is_x86_feature_detected!("bmi2") {
            return false;
        }
        // CPUID leaves 0 and 1 exist on every x86_64 CPU.
        let (vendor, version) = (__cpuid(0), __cpuid(1).eax);
        let mut name = [0u8; 12];
        name[..4].copy_from_slice(&vendor.ebx.to_le_bytes());
        name[4..8].copy_from_slice(&vendor.edx.to_le_bytes());
        name[8..].copy_from_slice(&vendor.ecx.to_le_bytes());
        !slow_pext_cpu(&name, version)
    })
}

/// `vendor`: the CPUID vendor string; `version`: CPUID leaf 1 EAX.
fn slow_pext_cpu(vendor: &[u8; 12], version: u32) -> bool {
    let base = (version >> 8) & 0xf;
    let family = if base == 0xf {
        base + ((version >> 20) & 0xff)
    } else {
        base
    };
    matches!(vendor, b"AuthenticAMD" | b"HygonGenuine") && family < 0x19
}

/// `_pext_u64(value, mask)` without the instruction: each run of set mask
/// bits is cut out with a shift and a mask and packed after the previous
/// ones. The masks here have at most 16 runs (one per pixel).
#[inline(always)]
fn pext_runs(value: u64, mut mask: u64) -> u64 {
    let (mut out, mut at) = (0u64, 0u32);
    while mask != 0 {
        let first = mask.trailing_zeros();
        let len = (!(mask >> first)).trailing_zeros();
        let bits = if len >= 64 {
            u64::MAX
        } else {
            (1u64 << len) - 1
        };
        out |= ((value >> first) & bits) << at;
        at += len;
        mask &= if first + len >= 64 {
            0
        } else {
            !0u64 << (first + len)
        };
    }
    out
}

/// Packs `records` into BC7 `out` blocks; `hw_pext` (only where
/// [`fast_pext`]) extracts fields with the PEXT instruction.
pub(super) fn decode(
    records: &[[u8; 32]],
    out: &mut [[u8; 16]],
    controls: &[Control],
    dictionary: &[History],
    hw_pext: bool,
) -> Result<(), Error> {
    if hw_pext && std::is_x86_feature_detected!("bmi2") {
        // SAFETY: BMI2 was detected.
        unsafe { decode_bmi2(records, out, controls, dictionary) }
    } else {
        decode_with::<false>(records, out, controls, dictionary)
    }
}

#[target_feature(enable = "bmi2")]
fn decode_bmi2(
    records: &[[u8; 32]],
    out: &mut [[u8; 16]],
    controls: &[Control],
    dictionary: &[History],
) -> Result<(), Error> {
    decode_with::<true>(records, out, controls, dictionary)
}

#[inline(always)]
fn decode_with<const HW: bool>(
    records: &[[u8; 32]],
    out: &mut [[u8; 16]],
    controls: &[Control],
    dictionary: &[History],
) -> Result<(), Error> {
    let zero = History::default();
    let mut history = [zero; HISTORY];
    for (i, (s, block)) in records.iter().zip(out).enumerate() {
        let (ep_ref, ix_ref) = references(s, true);
        let control = &controls[usize::from(s[31] & 15) << 5 | usize::from(s[30] & 31)];
        if control.ctrl == 0 {
            return Err(Error("unused BC7 control code"));
        }
        let base = &pick(i, ep_ref, &history, dictionary, &zero).ep;
        let common = control.subsets.min(usize::from((base.ctrl & 0xff) >> 6));
        let three = control.subsets == 3;
        let mut ep = Bc7Ep {
            ctrl: control.ctrl,
            ..Default::default()
        };
        let scale = row_bits(control.scale);
        let mask = row_bits(control.mask);
        if control.subsets > 0 {
            let raw = [
                s[4],
                s[5],
                s[6],
                s[7],
                s[8],
                s[9],
                if three { 0 } else { s[10] },
                if three { 0 } else { s[11] },
            ];
            ep.rows[0] = reconstruct_row(raw, base.rows[0], scale, mask);
        }
        if control.subsets > 1 {
            let raw = [
                s[12],
                s[13],
                s[14],
                s[15],
                s[16],
                s[17],
                if three { 0 } else { s[18] },
                if three { 0 } else { s[19] },
            ];
            ep.rows[1] = reconstruct_row(raw, base.rows[usize::from(common > 1)], scale, mask);
        }
        if three {
            // In three-subset modes the first two rows have only RGB.
            let raw = [s[20], s[21], s[10], s[11], s[18], s[19], 0, 0];
            ep.rows[2] =
                reconstruct_row(raw, base.rows[if common == 3 { 2 } else { 0 }], scale, mask);
        }
        let rx = &pick(i, ix_ref, &history, dictionary, &zero).ix;
        let ix = std::array::from_fn(|set| {
            let bits = control.index_bits[set];
            if bits != 0 {
                indices(s, set, bits, rx[set], control.index_live[set])
            } else {
                0
            }
        });
        history[i % HISTORY] = History { ep, ix };
        *block = pack::<HW>(control, &ep, ix);
    }
    Ok(())
}

#[inline]
fn reconstruct_row(raw: [u8; 8], base: [u16; 8], scale: __m128i, mask: __m128i) -> [u16; 8] {
    // SAFETY: SSE2 is part of the x86_64 baseline; both types of the
    // transmute are 16 bytes and all bit patterns are valid.
    unsafe {
        let zero = _mm_setzero_si128();
        let bytes = _mm_unpacklo_epi8(_mm_cvtsi64_si128(i64::from_le_bytes(raw)), zero);
        let sign = _mm_sub_epi16(zero, _mm_and_si128(bytes, _mm_set1_epi16(1)));
        let residual = _mm_xor_si128(_mm_srli_epi16::<1>(bytes), sign);
        let sum = _mm_add_epi16(row_bits(base), _mm_mullo_epi16(residual, scale));
        std::mem::transmute(_mm_and_si128(sum, mask))
    }
}

#[inline(always)]
fn pack<const HW: bool>(control: &Control, ep: &Bc7Ep, ix: [u64; 2]) -> [u8; 16] {
    let extract = |value: u64, mask: u64| {
        if HW {
            // SAFETY: HW is only set inside `decode_bmi2`, after BMI2 was detected.
            unsafe { _pext_u64(value, mask) }
        } else {
            pext_runs(value, mask)
        }
    };
    // PEXT also removes each anchor pixel's omitted index bit.
    let mut w = Bits {
        v: control.prefix.v,
        at: control.prefix.at,
    };
    let pair = |row: usize, ch: usize| {
        u64::from(ep.rows[row][2 * ch]) | u64::from(ep.rows[row][2 * ch + 1]) << 16
    };
    let pair01 = |ch| pair(0, ch) | pair(1, ch) << 32;
    let three = control.subsets == 3;

    for ch in control.order {
        let mask = control.fields[ch];
        let mut code = extract(pair01(ch), mask);
        let mut n = control.field_bits[ch];
        if three {
            let third = mask & 0xffff_ffff;
            code |= extract(pair(2, ch), third) << n;
            n += third.count_ones();
        }
        put(&mut w, code, n);
    }
    let mask = control.pbit_mask;
    let mut pbits = extract(pair01(0), mask);
    let mut count = control.pbit_count;
    if three {
        let third = mask & 0xffff_ffff;
        pbits |= extract(pair(2, 0), third) << count;
        count += third.count_ones();
    }
    put(&mut w, pbits, count);
    for set in control.index_order {
        let mask = control.index_masks[set];
        put(&mut w, extract(ix[set], mask), mask.count_ones());
    }
    w.v.to_le_bytes()
}

#[inline]
fn put(w: &mut Bits, v: u64, n: u32) {
    if w.at < 128 {
        w.v |= u128::from(v) << w.at;
    }
    w.at += n;
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A bit-at-a-time PEXT, the definition.
    fn pext_bits(value: u64, mask: u64) -> u64 {
        let (mut out, mut at) = (0, 0);
        for b in 0..64 {
            if mask >> b & 1 != 0 {
                out |= (value >> b & 1) << at;
                at += 1;
            }
        }
        out
    }

    #[test]
    fn pext_runs_matches_pext() {
        let mut seed = 0x0bad_5eed_1234_5678u64;
        let mut next = || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        let mut masks = vec![0, u64::MAX, 1, 1 << 63, 0x8000_0000_0000_0001];
        for ctrl in 0..=u16::MAX {
            let c = Control::new(ctrl);
            masks.extend(c.fields);
            masks.push(c.pbit_mask);
            masks.extend(c.index_masks);
            masks.extend(c.fields.map(|m| m & 0xffff_ffff));
        }
        masks.sort_unstable();
        masks.dedup();
        masks.extend((0..20_000).map(|_| next() & next()));
        let hw = std::is_x86_feature_detected!("bmi2");
        for &mask in &masks {
            for _ in 0..4 {
                let value = next();
                let want = pext_bits(value, mask);
                assert_eq!(pext_runs(value, mask), want, "{value:#x} {mask:#x}");
                if hw {
                    // SAFETY: BMI2 was detected.
                    assert_eq!(unsafe { _pext_u64(value, mask) }, want);
                }
            }
        }
    }

    #[test]
    fn zen2_and_older_amd_count_as_slow_pext() {
        // CPUID 1 EAX: Zen 2 (3600X) 0x00870F10, Zen 3 0x00A20F10, Zen 4
        // 0x00A60F12, Zen 1 0x00800F11, Hygon 0x00900F01, Intel Haswell 0x000306C3.
        assert!(slow_pext_cpu(b"AuthenticAMD", 0x0087_0F10));
        assert!(slow_pext_cpu(b"AuthenticAMD", 0x0080_0F11));
        assert!(slow_pext_cpu(b"HygonGenuine", 0x0090_0F01));
        assert!(!slow_pext_cpu(b"AuthenticAMD", 0x00A2_0F10));
        assert!(!slow_pext_cpu(b"AuthenticAMD", 0x00A6_0F12));
        assert!(!slow_pext_cpu(b"GenuineIntel", 0x0003_06C3));
    }
}
