//! The console's audio DSP (`chad.dll`): streams that convolve blocks of
//! float samples with an impulse response (reverb), or run other block
//! transforms, on a coprocessor.
//!
//! A title connects once with a memory block for the DSP, activates
//! streams, and submits one command per block (gains, an input and an
//! output buffer). Activation hands back a status block whose second word is
//! the ticket of the last completed command and whose fourth is its result;
//! the title checks it one block later and treats a late command as an
//! overrun. Commands complete when submitted here.
//!
//! Mono 1024-sample convolution streams are computed on the CPU using
//! partitioned frequency-domain convolution with a 2048-point radix-2 FFT.
//! Unsupported stream kinds, channel counts, or block sizes output silence.
#![allow(non_snake_case)]
#![allow(clippy::not_unsafe_ptr_arg_deref)]

use std::ffi::c_void;
use std::sync::atomic::{Ordering, fence};
use std::sync::{Mutex, OnceLock};

use super::xasync::E_INVALIDARG;
use super::xgameruntime::{HRESULT, S_OK};
use crate::{HleModule, hle_export};

const E_POINTER: HRESULT = 0x8000_4003_u32 as i32;
const E_OUTOFMEMORY: HRESULT = 0x8007_000E_u32 as i32;

const CONVOLUTION: u32 = 1;
/// Option bits that need a stereo stream, and one convolution refuses.
const STEREO_OPTIONS: u32 = 2 | 8;
const NOT_FOR_CONVOLUTION: u32 = 4;

const BLOCK_SIZE: usize = 1024;
const FFT_SIZE: usize = 2048;
const HALF_BINS: usize = 1024;
const FFT_LOG2: u32 = 11;
const IR_SENTINEL: u32 = 0xFFFF_ACE1;
const IFFT_SCALE: f32 = 2.0 / (FFT_SIZE as f32);

/// Whether mono convolutions are computed (`BOGDY_DSP_CONVOLVE=0`: their outputs are silence,
/// as before the DSP was computed; the speakers in the world, TVs and phone calls, go quiet).
/// An idea from the Gimzzy build (GPL-3.0), against crackling sound.
fn convolve_on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("BOGDY_DSP_CONVOLVE").is_none_or(|v| v != "0"))
}

/// What the computed convolutions are scaled by on top of the title's own gains
/// (`BOGDY_DSP_GAIN`, 0 to 4; default 1): below 1 for loud TVs and phone calls that clip.
fn dsp_gain() -> f32 {
    static GAIN: OnceLock<f32> = OnceLock::new();
    *GAIN.get_or_init(|| parse_dsp_gain(std::env::var("BOGDY_DSP_GAIN").ok().as_deref()))
}

fn parse_dsp_gain(value: Option<&str>) -> f32 {
    value
        .and_then(|v| v.trim().parse::<f32>().ok())
        .filter(|g| g.is_finite())
        .map_or(1.0, |g| g.clamp(0.0, 4.0))
}

#[cfg(test)]
#[test]
fn should_clamp_dsp_gain_and_default_to_one() {
    assert_eq!(parse_dsp_gain(None), 1.0);
    assert_eq!(parse_dsp_gain(Some("abc")), 1.0);
    assert_eq!(parse_dsp_gain(Some(" 0.5 ")), 0.5);
    assert_eq!(parse_dsp_gain(Some("9")), 4.0);
    assert_eq!(parse_dsp_gain(Some("-1")), 0.0);
    assert_eq!(parse_dsp_gain(Some("NaN")), 1.0);
}

/// `BOGDY_REVERB_BYPASS=1` (opt-in, default 0 = the convolution is
/// computed): a convolution stream passes its dry input through with the
/// command's gain ramp instead (port of larp 355755b7 #2023): no reverb CPU
/// on the main game thread, but TVs, phones and rooms sound dry.
fn reverb_bypass() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let on = parse_reverb_bypass(std::env::var("BOGDY_REVERB_BYPASS").ok().as_deref());
        if on {
            tracing::info!("audio DSP: convolution reverb bypassed, dry input passed through (BOGDY_REVERB_BYPASS=1)");
        }
        on
    })
}

fn parse_reverb_bypass(value: Option<&str>) -> bool {
    value.is_some_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "on" | "true" | "yes"))
}

/// Dry bypass of a convolution stream, with the command's gain ramp.
fn dry_passthrough(input: &[f32], output: &mut [f32], gains: [f32; 2]) {
    let gain_step = (gains[1] - gains[0]) / (BLOCK_SIZE as f32);
    for i in 0..BLOCK_SIZE {
        output[i] = input[i] * (gains[0] + gain_step * i as f32);
    }
}

#[cfg(test)]
#[test]
fn should_bypass_reverb_only_when_asked_and_keep_the_gain_ramp() {
    assert!(!parse_reverb_bypass(None));
    assert!(!parse_reverb_bypass(Some("0")));
    assert!(parse_reverb_bypass(Some(" 1 ")));
    assert!(parse_reverb_bypass(Some("ON")));
    let input = vec![1.0f32; BLOCK_SIZE];
    let mut output = vec![0.0f32; BLOCK_SIZE];
    dry_passthrough(&input, &mut output, [0.25, 0.75]);
    assert!((output[0] - 0.25).abs() < 1e-6);
    assert!((output[BLOCK_SIZE - 1] - (0.25 + 0.5 * 1023.0 / 1024.0)).abs() < 1e-6);
}

#[derive(Clone, Copy, Default)]
struct Complex {
    re: f32,
    im: f32,
}

impl Complex {
    const ZERO: Self = Self { re: 0.0, im: 0.0 };

    #[inline]
    fn conj(self) -> Self {
        Self {
            re: self.re,
            im: -self.im,
        }
    }

    #[inline]
    fn mul(self, rhs: Self) -> Self {
        Self {
            re: self.re * rhs.re - self.im * rhs.im,
            im: self.re * rhs.im + self.im * rhs.re,
        }
    }

    #[inline]
    fn mul_add_to(&self, rhs: Self, acc: &mut Self) {
        acc.re += self.re * rhs.re - self.im * rhs.im;
        acc.im += self.re * rhs.im + self.im * rhs.re;
    }
}

struct FftPlan {
    bit_rev: [u16; FFT_SIZE],
    fwd_twiddles: Vec<Complex>,
    inv_twiddles: Vec<Complex>,
}

static FFT_PLAN: OnceLock<FftPlan> = OnceLock::new();

fn fft_plan() -> &'static FftPlan {
    FFT_PLAN.get_or_init(|| {
        let mut bit_rev = [0u16; FFT_SIZE];
        let shift = u16::BITS - FFT_LOG2;
        for i in 0..FFT_SIZE {
            bit_rev[i] = (i as u16).reverse_bits() >> shift;
        }
        let mut fwd_twiddles = Vec::with_capacity(FFT_SIZE - 1);
        let mut inv_twiddles = Vec::with_capacity(FFT_SIZE - 1);
        for stage in 0..FFT_LOG2 {
            let half = 1usize << stage;
            let len = (half << 1) as f64;
            for k in 0..half {
                let angle = 2.0 * std::f64::consts::PI * (k as f64) / len;
                let (sin, cos) = angle.sin_cos();
                fwd_twiddles.push(Complex {
                    re: cos as f32,
                    im: -sin as f32,
                });
                inv_twiddles.push(Complex {
                    re: cos as f32,
                    im: sin as f32,
                });
            }
        }
        FftPlan {
            bit_rev,
            fwd_twiddles,
            inv_twiddles,
        }
    })
}

/// In-place radix-2 DIT FFT (unnormalized for both forward and inverse).
fn fft(buf: &mut [Complex; FFT_SIZE], inverse: bool) {
    let plan = fft_plan();
    for i in 0..FFT_SIZE {
        let j = plan.bit_rev[i] as usize;
        if i < j {
            buf.swap(i, j);
        }
    }
    let twiddles_all = if inverse {
        &plan.inv_twiddles
    } else {
        &plan.fwd_twiddles
    };
    for stage in 0..FFT_LOG2 {
        let half = 1usize << stage;
        let step = half << 1;
        let twiddles = &twiddles_all[(half - 1)..(half - 1 + half)];
        for block_start in (0..FFT_SIZE).step_by(step) {
            for k in 0..half {
                let i0 = block_start + k;
                let i1 = i0 + half;
                let t = buf[i1].mul(twiddles[k]);
                let u = buf[i0];
                buf[i0] = Complex {
                    re: u.re + t.re,
                    im: u.im + t.im,
                };
                buf[i1] = Complex {
                    re: u.re - t.re,
                    im: u.im - t.im,
                };
            }
        }
    }
}

/// Whether the convolution keeps its spectra as separate real and imaginary
/// arrays (`BOGDY_DSP_SOA`, default on; `=0` the V1.5 array of complex
/// pairs). The split form lets the partitioned multiply-accumulate run 8
/// bins a step on AVX2. Both forms compute every bin with the same
/// operations in the same order (Rust does not fuse them into FMA), so their
/// outputs are the same.
fn dsp_soa() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("BOGDY_DSP_SOA").is_none_or(|v| v != "0"))
}

/// Whether the split form transforms with the real-input FFT
/// (`BOGDY_DSP_REAL_FFT`, default on; `=0` the 2048-point complex FFT of
/// V1.5): the 2048 real samples go through one 1024-point complex FFT of
/// split real/imaginary arrays (half of it zero, its first stage skipped),
/// and the spectrum is unpacked from it; the inverse packs the Hermitian
/// spectrum the same way. Same transform, other rounding: the outputs agree
/// with V1.5's to 1e-6 (unit test). Only with the split form (`BOGDY_DSP_SOA`).
fn dsp_real_fft() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("BOGDY_DSP_REAL_FFT").is_none_or(|v| v != "0"))
}

/// Whether the split form skips silence (`BOGDY_DSP_SKIP_SILENCE`, default
/// on; `=0` transforms every block): an all-zero input block puts a zero
/// spectrum in the ring without a transform, zero partitions add nothing to
/// the sum, and while the whole ring is zero the output is zero without the
/// sum or the inverse transform (a TV or phone that says nothing).
fn dsp_skip_silence() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("BOGDY_DSP_SKIP_SILENCE").is_none_or(|v| v != "0"))
}

/// Points of the complex FFT the real-input transform uses.
const HALF_FFT: usize = FFT_SIZE / 2;
const HALF_FFT_LOG2: u32 = FFT_LOG2 - 1;

/// Tables of the real-input transform ([`dsp_real_fft`]).
struct RealPlan {
    /// 10-bit reversal: a decimation-in-frequency FFT leaves bin `k` at
    /// `rev[k]`.
    rev: [u16; HALF_FFT],
    /// Per stage of half size `h` (at `h - 1`, `h` of them): `e^{-2πik/2h}`
    /// (forward) and `e^{+2πik/2h}` (inverse), real and imaginary parts.
    fw_re: Vec<f32>,
    fw_im: Vec<f32>,
    iw_re: Vec<f32>,
    iw_im: Vec<f32>,
    /// `e^{-iπk/1024}` for the unpacking (its conjugate packs).
    post_re: Vec<f32>,
    post_im: Vec<f32>,
}

fn real_plan() -> &'static RealPlan {
    static PLAN: OnceLock<RealPlan> = OnceLock::new();
    PLAN.get_or_init(|| {
        let mut rev = [0u16; HALF_FFT];
        let shift = u16::BITS - HALF_FFT_LOG2;
        for (i, r) in rev.iter_mut().enumerate() {
            *r = (i as u16).reverse_bits() >> shift;
        }
        let (mut fw_re, mut fw_im) = (vec![0.0f32; HALF_FFT], vec![0.0f32; HALF_FFT]);
        let (mut iw_re, mut iw_im) = (vec![0.0f32; HALF_FFT], vec![0.0f32; HALF_FFT]);
        let mut h = 1usize;
        while h < HALF_FFT {
            for k in 0..h {
                let angle = std::f64::consts::PI * (k as f64) / (h as f64);
                let (sin, cos) = angle.sin_cos();
                fw_re[h - 1 + k] = cos as f32;
                fw_im[h - 1 + k] = -sin as f32;
                iw_re[h - 1 + k] = cos as f32;
                iw_im[h - 1 + k] = sin as f32;
            }
            h <<= 1;
        }
        let (mut post_re, mut post_im) = (vec![0.0f32; HALF_FFT], vec![0.0f32; HALF_FFT]);
        for k in 0..HALF_FFT {
            let angle = std::f64::consts::PI * (k as f64) / (HALF_FFT as f64);
            let (sin, cos) = angle.sin_cos();
            post_re[k] = cos as f32;
            post_im[k] = -sin as f32;
        }
        RealPlan { rev, fw_re, fw_im, iw_re, iw_im, post_re, post_im }
    })
}

/// In-place radix-2 decimation-in-frequency FFT of `HALF_FFT` points in
/// split form (natural order in, bit-reversed out, unnormalized), with the
/// twiddles `w_re`/`w_im`. `upper_zero`: the second half of the input is
/// zero and is not read (the first stage is then a copy and a twiddle).
/// Each butterfly's inner loop runs over contiguous arrays, so it
/// vectorizes once a stage's half is 8 or more.
fn fft_dif_split(
    re: &mut [f32; HALF_FFT],
    im: &mut [f32; HALF_FFT],
    w_re: &[f32],
    w_im: &[f32],
    upper_zero: bool,
) {
    let mut half = HALF_FFT / 2;
    if upper_zero {
        let (lo_r, hi_r) = re.split_at_mut(half);
        let (lo_i, hi_i) = im.split_at_mut(half);
        let (tr, ti) = (&w_re[half - 1..2 * half - 1], &w_im[half - 1..2 * half - 1]);
        for k in 0..half {
            let (ar, ai) = (lo_r[k], lo_i[k]);
            hi_r[k] = ar * tr[k] - ai * ti[k];
            hi_i[k] = ar * ti[k] + ai * tr[k];
        }
        half /= 2;
    }
    while half >= 4 {
        let step = 2 * half;
        let (tr, ti) = (&w_re[half - 1..step - 1], &w_im[half - 1..step - 1]);
        for (br, bi) in re.chunks_exact_mut(step).zip(im.chunks_exact_mut(step)) {
            let (lo_r, hi_r) = br.split_at_mut(half);
            let (lo_i, hi_i) = bi.split_at_mut(half);
            let lanes = lo_r.iter_mut().zip(lo_i.iter_mut()).zip(hi_r.iter_mut().zip(hi_i.iter_mut()));
            for (((lr, li), (hr, hi)), (&wr, &wi)) in lanes.zip(tr.iter().zip(ti)) {
                let (ar, ai, cr, ci) = (*lr, *li, *hr, *hi);
                *lr = ar + cr;
                *li = ai + ci;
                let (dr, di) = (ar - cr, ai - ci);
                *hr = dr * wr - di * wi;
                *hi = dr * wi + di * wr;
            }
        }
        half /= 2;
    }
    // The last two stages (halves 2 and 1) together, four points a block:
    // their twiddles are 1 and `w_im[2]` times i (∓i), so no multiplies.
    let sign = w_im[2];
    for (b_r, b_i) in re.chunks_exact_mut(4).zip(im.chunks_exact_mut(4)) {
        let (x0r, x1r, x2r, x3r) = (b_r[0], b_r[1], b_r[2], b_r[3]);
        let (x0i, x1i, x2i, x3i) = (b_i[0], b_i[1], b_i[2], b_i[3]);
        let (a0r, a0i) = (x0r + x2r, x0i + x2i);
        let (a1r, a1i) = (x1r + x3r, x1i + x3i);
        let (a2r, a2i) = (x0r - x2r, x0i - x2i);
        // (x1 - x3) * (sign * i)
        let (dr, di) = (x1r - x3r, x1i - x3i);
        let (a3r, a3i) = (-di * sign, dr * sign);
        b_r[0] = a0r + a1r;
        b_i[0] = a0i + a1i;
        b_r[1] = a0r - a1r;
        b_i[1] = a0i - a1i;
        b_r[2] = a2r + a3r;
        b_i[2] = a2i + a3i;
        b_r[3] = a2r - a3r;
        b_i[3] = a2i - a3i;
    }
}

/// The first `HALF_BINS` bins of the 2048-point DFT of `input` (1024
/// samples, then 1024 zeros) into `out_re`/`out_im`, through a 1024-point
/// complex FFT of the even and odd samples in `zr`/`zi` (scratch).
fn forward_real(
    input: &[f32],
    zr: &mut [f32; HALF_FFT],
    zi: &mut [f32; HALF_FFT],
    out_re: &mut [f32; HALF_BINS],
    out_im: &mut [f32; HALF_BINS],
) {
    let plan = real_plan();
    for n in 0..HALF_FFT / 2 {
        zr[n] = input[2 * n];
        zi[n] = input[2 * n + 1];
    }
    fft_dif_split(zr, zi, &plan.fw_re, &plan.fw_im, true);
    for k in 0..HALF_BINS {
        let a = plan.rev[k] as usize;
        let b = plan.rev[(HALF_FFT - k) & (HALF_FFT - 1)] as usize;
        let (pr, pi) = (zr[a], zi[a]);
        // conj(Z[N/2 - k])
        let (cr, ci) = (zr[b], -zi[b]);
        let (er, ei) = (0.5 * (pr + cr), 0.5 * (pi + ci));
        // (Z[k] - conj(Z[N/2 - k])) / 2i
        let (or, oi) = (0.5 * (pi - ci), -0.5 * (pr - cr));
        let (wr, wi) = (plan.post_re[k], plan.post_im[k]);
        out_re[k] = er + (wr * or - wi * oi);
        out_im[k] = ei + (wr * oi + wi * or);
    }
}

/// The real parts of the unnormalized 2048-point inverse DFT of the
/// spectrum `x_re`/`x_im` (bins 0..1024; bin 1024 zero, bin 0's imaginary
/// part dropped, the rest mirrored conjugate) as V1.5's complex inverse
/// gives them: afterwards sample `n` is at `zr[rev[n / 2]]` (even `n`) or
/// `zi[rev[n / 2]]` (odd `n`).
fn inverse_real(
    x_re: &[f32; HALF_BINS],
    x_im: &[f32; HALF_BINS],
    zr: &mut [f32; HALF_FFT],
    zi: &mut [f32; HALF_FFT],
) {
    let plan = real_plan();
    for k in 0..HALF_FFT {
        let (ar, ai) = if k == 0 { (x_re[0], 0.0) } else { (x_re[k], x_im[k]) };
        // conj(X[N/2 - k]); X[N/2] is zero.
        let (br, bi) = if k == 0 { (0.0, 0.0) } else { (x_re[HALF_FFT - k], -x_im[HALF_FFT - k]) };
        let (er, ei) = (ar + br, ai + bi);
        let (dr, di) = (ar - br, ai - bi);
        // (X[k] - conj(X[N/2 - k])) e^{+iπk/1024}
        let (c, s) = (plan.post_re[k], -plan.post_im[k]);
        let (or, oi) = (dr * c - di * s, dr * s + di * c);
        zr[k] = er - oi;
        zi[k] = ei + or;
    }
    fft_dif_split(zr, zi, &plan.iw_re, &plan.iw_im, false);
}

/// The spectra of the split form: by partition, the IR's and the input
/// ring's real and imaginary halves, and the sum's.
struct SoaSpectra {
    ir_re: Vec<[f32; HALF_BINS]>,
    ir_im: Vec<[f32; HALF_BINS]>,
    ring_re: Vec<[f32; HALF_BINS]>,
    ring_im: Vec<[f32; HALF_BINS]>,
    acc_re: Box<[f32; HALF_BINS]>,
    acc_im: Box<[f32; HALF_BINS]>,
    /// The real-input transform ([`dsp_real_fft`]) and its scratch.
    real: bool,
    zr: Box<[f32; HALF_FFT]>,
    zi: Box<[f32; HALF_FFT]>,
    /// Silence skipped ([`dsp_skip_silence`]); by ring slot, whether its
    /// spectrum may be other than zero.
    skip: bool,
    live: Vec<bool>,
}

/// `acc += x * h` per bin, complex, in the split form: the operations of
/// [`Complex::mul_add_to`] in its order.
#[inline]
fn mac_soa(
    acc_re: &mut [f32; HALF_BINS],
    acc_im: &mut [f32; HALF_BINS],
    x_re: &[f32; HALF_BINS],
    x_im: &[f32; HALF_BINS],
    h_re: &[f32; HALF_BINS],
    h_im: &[f32; HALF_BINS],
) {
    for b in 0..HALF_BINS {
        let (xr, xi, hr, hi) = (x_re[b], x_im[b], h_re[b], h_im[b]);
        acc_re[b] += xr * hr - xi * hi;
        acc_im[b] += xr * hi + xi * hr;
    }
}

struct ConvolutionState {
    /// The V1.5 form's spectra (empty in the split form).
    ir_partitions: Vec<Complex>,
    num_partitions: usize,
    ring: Vec<Complex>,
    ring_head: usize,
    fft_buf: Box<[Complex; FFT_SIZE]>,
    /// The split form's spectra ([`dsp_soa`]).
    soa: Option<Box<SoaSpectra>>,
}

impl ConvolutionState {
    /// Parses a partitioned frequency-domain IR for mono 1024-sample convolution.
    fn from_desc(desc: &StreamDesc) -> Option<Self> {
        Self::from_desc_with(desc, dsp_soa())
    }

    /// [`ConvolutionState::from_desc`] in the split form (`soa`, with the
    /// switched real-input transform and silence skip) or the V1.5 one.
    fn from_desc_with(desc: &StreamDesc, soa: bool) -> Option<Self> {
        Self::from_desc_mode(desc, soa, dsp_real_fft(), dsp_skip_silence())
    }

    /// [`ConvolutionState::from_desc`] in the split form (`soa`, transformed
    /// by the real-input FFT if `real`, skipping silence if `skip`) or the
    /// V1.5 one.
    fn from_desc_mode(desc: &StreamDesc, soa: bool, real: bool, skip: bool) -> Option<Self> {
        let (kind, frames, channels, ir_floats, ir) =
            (desc.kind, desc.frames, desc.channels, desc.ir_floats, desc.ir);
        if kind != CONVOLUTION || channels != 1 || frames != BLOCK_SIZE as u32 || ir.is_null() {
            return None;
        }
        let mut num_partitions = (ir_floats as usize) / FFT_SIZE;
        if num_partitions == 0 {
            return None;
        }
        // SAFETY: `ir` is non-null and the title provides at least `ir_floats` f32 values.
        let ir_slice = unsafe { std::slice::from_raw_parts(ir, num_partitions * FFT_SIZE) };
        if ir_slice[(num_partitions - 1) * FFT_SIZE].to_bits() == IR_SENTINEL {
            num_partitions -= 1;
        }
        if num_partitions == 0 {
            return None;
        }
        if soa {
            let mut ir_re = vec![[0.0f32; HALF_BINS]; num_partitions];
            let mut ir_im = vec![[0.0f32; HALF_BINS]; num_partitions];
            for p in 0..num_partitions {
                let part = &ir_slice[p * FFT_SIZE..(p + 1) * FFT_SIZE];
                for b in 0..HALF_BINS {
                    ir_re[p][b] = part[2 * b];
                    ir_im[p][b] = part[2 * b + 1];
                }
            }
            return Some(Self {
                ir_partitions: Vec::new(),
                num_partitions,
                ring: Vec::new(),
                ring_head: 0,
                fft_buf: Box::new([Complex::ZERO; FFT_SIZE]),
                soa: Some(Box::new(SoaSpectra {
                    ir_re,
                    ir_im,
                    ring_re: vec![[0.0f32; HALF_BINS]; num_partitions],
                    ring_im: vec![[0.0f32; HALF_BINS]; num_partitions],
                    acc_re: Box::new([0.0f32; HALF_BINS]),
                    acc_im: Box::new([0.0f32; HALF_BINS]),
                    real,
                    zr: Box::new([0.0f32; HALF_FFT]),
                    zi: Box::new([0.0f32; HALF_FFT]),
                    skip,
                    live: vec![false; num_partitions],
                })),
            });
        }
        let mut ir_partitions = Vec::with_capacity(num_partitions * HALF_BINS);
        for p in 0..num_partitions {
            let part = &ir_slice[p * FFT_SIZE..(p + 1) * FFT_SIZE];
            for b in 0..HALF_BINS {
                ir_partitions.push(Complex {
                    re: part[2 * b],
                    im: part[2 * b + 1],
                });
            }
        }
        Some(Self {
            ir_partitions,
            num_partitions,
            ring: vec![Complex::ZERO; num_partitions * HALF_BINS],
            ring_head: 0,
            fft_buf: Box::new([Complex::ZERO; FFT_SIZE]),
            soa: None,
        })
    }

    fn process(&mut self, input: &[f32], output: &mut [f32], gains: [f32; 2]) {
        if self.soa.as_ref().is_some_and(|s| s.real || s.skip) {
            self.process_split(input, output, gains);
            return;
        }
        for i in 0..BLOCK_SIZE {
            self.fft_buf[i] = Complex {
                re: input[i],
                im: 0.0,
            };
        }
        self.fft_buf[BLOCK_SIZE..FFT_SIZE].fill(Complex::ZERO);

        fft(&mut self.fft_buf, false);

        if let Some(soa) = self.soa.as_deref_mut() {
            let SoaSpectra { ir_re, ir_im, ring_re, ring_im, acc_re, acc_im, .. } = soa;
            let head = self.ring_head;
            for b in 0..HALF_BINS {
                ring_re[head][b] = self.fft_buf[b].re;
                ring_im[head][b] = self.fft_buf[b].im;
            }
            acc_re.fill(0.0);
            acc_im.fill(0.0);
            for k in 0..self.num_partitions {
                let slot = (self.ring_head + self.num_partitions - k) % self.num_partitions;
                mac_soa(acc_re, acc_im, &ring_re[slot], &ring_im[slot], &ir_re[k], &ir_im[k]);
            }
            for b in 0..HALF_BINS {
                self.fft_buf[b] = Complex { re: acc_re[b], im: acc_im[b] };
            }
        } else {
            let head_offset = self.ring_head * HALF_BINS;
            self.ring[head_offset..head_offset + HALF_BINS]
                .copy_from_slice(&self.fft_buf[..HALF_BINS]);

            self.fft_buf[..HALF_BINS].fill(Complex::ZERO);
            for k in 0..self.num_partitions {
                let slot = (self.ring_head + self.num_partitions - k) % self.num_partitions;
                let x_part = &self.ring[slot * HALF_BINS..(slot + 1) * HALF_BINS];
                let ir_part = &self.ir_partitions[k * HALF_BINS..(k + 1) * HALF_BINS];
                for b in 0..HALF_BINS {
                    x_part[b].mul_add_to(ir_part[b], &mut self.fft_buf[b]);
                }
            }
        }

        self.ring_head = (self.ring_head + 1) % self.num_partitions;

        self.fft_buf[HALF_BINS] = Complex::ZERO;
        for b in 1..HALF_BINS {
            self.fft_buf[FFT_SIZE - b] = self.fft_buf[b].conj();
        }

        fft(&mut self.fft_buf, true);

        let gain_start = gains[0];
        let gain_step = (gains[1] - gains[0]) / (BLOCK_SIZE as f32);
        for i in 0..BLOCK_SIZE {
            let gain = gain_start + gain_step * (i as f32);
            output[i] = self.fft_buf[BLOCK_SIZE + i].re * IFFT_SCALE * gain;
        }
    }

    /// [`ConvolutionState::process`] in the split form with the real-input
    /// transform ([`dsp_real_fft`]) or the silence skip ([`dsp_skip_silence`])
    /// on: the same convolution.
    fn process_split(&mut self, input: &[f32], output: &mut [f32], gains: [f32; 2]) {
        let n = self.num_partitions;
        let head = self.ring_head;
        let soa = self.soa.as_deref_mut().expect("the split form");
        let SoaSpectra { ir_re, ir_im, ring_re, ring_im, acc_re, acc_im, real, zr, zi, skip, live } = soa;
        let (real, skip) = (*real, *skip);
        // The input's spectrum into the ring.
        if skip && input[..BLOCK_SIZE].iter().all(|&s| s == 0.0) {
            ring_re[head].fill(0.0);
            ring_im[head].fill(0.0);
            live[head] = false;
        } else {
            if real {
                forward_real(input, zr, zi, &mut ring_re[head], &mut ring_im[head]);
            } else {
                for i in 0..BLOCK_SIZE {
                    self.fft_buf[i] = Complex { re: input[i], im: 0.0 };
                }
                self.fft_buf[BLOCK_SIZE..FFT_SIZE].fill(Complex::ZERO);
                fft(&mut self.fft_buf, false);
                for b in 0..HALF_BINS {
                    ring_re[head][b] = self.fft_buf[b].re;
                    ring_im[head][b] = self.fft_buf[b].im;
                }
            }
            live[head] = true;
        }
        self.ring_head = (head + 1) % n;
        let gain_start = gains[0];
        let gain_step = (gains[1] - gains[0]) / (BLOCK_SIZE as f32);
        if skip && !live.iter().any(|&l| l) {
            // Every partition's input is silence: so is the sum.
            for (i, o) in output[..BLOCK_SIZE].iter_mut().enumerate() {
                let gain = gain_start + gain_step * (i as f32);
                *o = 0.0 * IFFT_SCALE * gain;
            }
            return;
        }
        acc_re.fill(0.0);
        acc_im.fill(0.0);
        for k in 0..n {
            let slot = (head + n - k) % n;
            if skip && !live[slot] {
                continue;
            }
            mac_soa(acc_re, acc_im, &ring_re[slot], &ring_im[slot], &ir_re[k], &ir_im[k]);
        }
        if real {
            inverse_real(acc_re, acc_im, zr, zi);
            let rev = &real_plan().rev;
            for (i, o) in output[..BLOCK_SIZE].iter_mut().enumerate() {
                let p = rev[HALF_FFT / 2 + i / 2] as usize;
                let y = if i % 2 == 0 { zr[p] } else { zi[p] };
                let gain = gain_start + gain_step * (i as f32);
                *o = y * IFFT_SCALE * gain;
            }
            return;
        }
        for b in 0..HALF_BINS {
            self.fft_buf[b] = Complex { re: acc_re[b], im: acc_im[b] };
        }
        self.fft_buf[HALF_BINS] = Complex::ZERO;
        for b in 1..HALF_BINS {
            self.fft_buf[FFT_SIZE - b] = self.fft_buf[b].conj();
        }
        fft(&mut self.fft_buf, true);
        for (i, o) in output[..BLOCK_SIZE].iter_mut().enumerate() {
            let gain = gain_start + gain_step * (i as f32);
            *o = self.fft_buf[BLOCK_SIZE + i].re * IFFT_SCALE * gain;
        }
    }
}

pub struct Dsp {
    max_streams: u32,
    active: Mutex<u32>,
}

/// What activation describes.
#[repr(C, packed)]
pub struct StreamDesc {
    kind: u32,
    options: u32,
    frames: u32,
    channels: u32,
    ir_floats: u32,
    ir: *const f32,
}

/// The status block a stream's owner polls.
#[repr(C)]
pub struct Status {
    submitted: u32,
    completed: u32,
    reserved: u32,
    result: HRESULT,
}

pub struct Stream {
    dsp: *mut Dsp,
    frames: u32,
    channels: u32,
    status: Box<Status>,
    convolution: Option<ConvolutionState>,
}

/// One block of work.
#[repr(C)]
pub struct Command {
    gains: [f32; 2],
    input: *const f32,
    output: *mut f32,
    reserved: u64,
}

pub extern "system" fn XDspConnectWithMaximumStreamLimit(
    base: *mut c_void,
    base_length: u32,
    ir_seconds: u32,
    max_streams: u32,
    max_channels: u32,
    out: *mut *mut Dsp,
) -> HRESULT {
    if base.is_null()
        || !(0x1_0000..=0x1F40_0000).contains(&base_length)
        || ir_seconds > 0x80
        || max_streams > 0x100
        || max_channels > 2
    {
        return E_INVALIDARG;
    }
    if out.is_null() {
        return E_POINTER;
    }
    tracing::debug!(
        base_length,
        ir_seconds,
        max_streams,
        max_channels,
        "audio DSP: connected"
    );
    let dsp = Box::new(Dsp {
        max_streams,
        active: Mutex::new(0),
    });
    // SAFETY: checked non-null.
    unsafe { out.write(Box::into_raw(dsp)) };
    S_OK
}

pub extern "system" fn XDspDisconnect(dsp: *mut Dsp) -> HRESULT {
    if dsp.is_null() {
        return E_INVALIDARG;
    }
    // SAFETY: made by `XDspConnectWithMaximumStreamLimit`; disconnected
    // once, after its streams.
    drop(unsafe { Box::from_raw(dsp) });
    S_OK
}

fn valid(desc: &StreamDesc) -> bool {
    let (kind, options, frames, channels) = (desc.kind, desc.options, desc.frames, desc.channels);
    let shape = if kind == CONVOLUTION {
        (1..=2).contains(&channels)
            && matches!(frames, 0x200 | 0x400)
            && options & NOT_FOR_CONVOLUTION == 0
    } else {
        channels == 1 && matches!(frames, 0x200 | 0x400 | 0x800)
    };
    shape && (options & STEREO_OPTIONS == 0 || channels == 2)
}

pub extern "system" fn XDspActivate(
    dsp: *mut Dsp,
    desc: *const StreamDesc,
    status: *mut *const Status,
    stream: *mut *mut Stream,
) -> HRESULT {
    if status.is_null() || stream.is_null() {
        return E_POINTER;
    }
    if dsp.is_null() || desc.is_null() {
        return E_INVALIDARG;
    }
    // SAFETY: checked non-null; the title passes its description.
    let desc = unsafe { &*desc };
    if !valid(desc) {
        return E_INVALIDARG;
    }
    let (kind, options, frames, channels) = (desc.kind, desc.options, desc.frames, desc.channels);
    tracing::trace!(
        kind,
        options,
        frames,
        channels,
        "audio DSP stream: activated"
    );
    {
        // SAFETY: a connection from `XDspConnectWithMaximumStreamLimit`.
        let dsp = unsafe { &*dsp };
        let mut active = dsp.active.lock().unwrap_or_else(|e| e.into_inner());
        if *active >= dsp.max_streams {
            return E_OUTOFMEMORY;
        }
        *active += 1;
    }
    let new = Box::new(Stream {
        dsp,
        frames: desc.frames,
        channels: desc.channels,
        status: Box::new(Status {
            submitted: 0,
            completed: 0,
            reserved: 0,
            result: S_OK,
        }),
        convolution: ConvolutionState::from_desc(desc),
    });
    // SAFETY: checked non-null.
    unsafe {
        status.write(&*new.status);
        stream.write(Box::into_raw(new));
    }
    S_OK
}

pub extern "system" fn XDspDeactivate(stream: *mut Stream) -> HRESULT {
    if stream.is_null() {
        return E_INVALIDARG;
    }
    // SAFETY: made by `XDspActivate`; deactivated once.
    let stream = unsafe { Box::from_raw(stream) };
    // SAFETY: the connection outlives its streams.
    let dsp = unsafe { &*stream.dsp };
    *dsp.active.lock().unwrap_or_else(|e| e.into_inner()) -= 1;
    S_OK
}

/// Processes one block and publishes completion: mono 1024-sample convolution
/// runs on the CPU; unsupported modes write silence.
pub extern "system" fn XDspSubmitCommand(
    stream: *mut Stream,
    command: *const Command,
    ticket: *mut u32,
) -> HRESULT {
    if stream.is_null() || command.is_null() {
        return E_INVALIDARG;
    }
    // SAFETY: a stream from `XDspActivate`, the title's command.
    let (stream, command) = unsafe { (&mut *stream, &*command) };
    if !command.output.is_null() {
        if let Some(conv) = stream.convolution.as_mut()
            && !command.input.is_null()
            && convolve_on()
        {
            // SAFETY: mono 1024-sample convolution stream; title provides one
            // `BLOCK_SIZE` input block and one `BLOCK_SIZE` output block.
            let (input, output) = unsafe {
                (
                    std::slice::from_raw_parts(command.input, BLOCK_SIZE),
                    std::slice::from_raw_parts_mut(command.output, BLOCK_SIZE),
                )
            };
            let gain = dsp_gain();
            if reverb_bypass() {
                dry_passthrough(input, output, command.gains.map(|g| g * gain));
            } else {
                conv.process(input, output, command.gains.map(|g| g * gain));
            }
        } else {
            let samples = (stream.frames * stream.channels) as usize;
            // SAFETY: the title's output buffer holds one block of the stream.
            unsafe { std::ptr::write_bytes(command.output, 0, samples) };
        }
    }
    let status = &mut *stream.status;
    let next = status.submitted.wrapping_add(1);
    // SAFETY: the status block is read by title code on other threads; the
    // release fence ensures output samples are visible before `completed`.
    unsafe {
        std::ptr::write_volatile(&mut status.submitted, next);
        std::ptr::write_volatile(&mut status.result, S_OK);
        fence(Ordering::Release);
        std::ptr::write_volatile(&mut status.completed, next);
    }
    if !ticket.is_null() {
        // SAFETY: optional out parameter.
        unsafe { ticket.write(next) };
    }
    S_OK
}

pub(crate) fn module() -> HleModule {
    HleModule {
        name: "dsp",
        dlls: &["chad.dll"],
        exports: vec![
            hle_export!(XDspConnectWithMaximumStreamLimit),
            hle_export!(XDspDisconnect),
            hle_export!(XDspActivate),
            hle_export!(XDspDeactivate),
            hle_export!(XDspSubmitCommand),
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_desc(kind: u32, frames: u32, channels: u32, ir: &[f32]) -> StreamDesc {
        StreamDesc {
            kind,
            options: 0,
            frames,
            channels,
            ir_floats: ir.len() as u32,
            ir: if ir.is_empty() {
                std::ptr::null()
            } else {
                ir.as_ptr()
            },
        }
    }

    #[test]
    fn convolution_bin_scale_and_gain_ramp() {
        let mut ir = vec![0.0f32; FFT_SIZE];
        ir[2 * 4] = 1.0;

        let desc = make_desc(CONVOLUTION, BLOCK_SIZE as u32, 1, &ir);
        let mut conv = ConvolutionState::from_desc(&desc).expect("mono 1024 convolution");

        let mut input = vec![0.0f32; BLOCK_SIZE];
        input[0] = 1.0;
        let mut output = vec![0.0f32; BLOCK_SIZE];

        conv.process(&input, &mut output, [0.25, 0.75]);

        for (i, &sample) in output.iter().enumerate() {
            let n = (BLOCK_SIZE + i) as f32;
            let gain = 0.25 + 0.5 * (i as f32 / BLOCK_SIZE as f32);
            let expected =
                2.0 * (2.0 * std::f32::consts::PI * 4.0 * n / FFT_SIZE as f32).cos()
                    * IFFT_SCALE
                    * gain;
            assert!(
                (sample - expected).abs() < 1e-5,
                "sample {i}: got {sample}, expected {expected}"
            );
        }
    }

    #[test]
    fn split_spectra_match_the_v15_form_on_random_input() {
        // A small LCG for repeatable noise in [-1, 1).
        let mut x = 0x1234_5678_u32;
        let mut noise = move || {
            x = x.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (x >> 8) as f32 / (1u32 << 23) as f32 - 1.0
        };
        for partitions in [1usize, 3, 7] {
            let ir: Vec<f32> = (0..partitions * FFT_SIZE).map(|_| noise() * 0.05).collect();
            let desc = make_desc(CONVOLUTION, BLOCK_SIZE as u32, 1, &ir);
            let mut old = ConvolutionState::from_desc_with(&desc, false).expect("V1.5 form");
            let mut new = ConvolutionState::from_desc_with(&desc, true).expect("split form");
            assert!(old.soa.is_none() && new.soa.is_some());
            let mut out_old = vec![0.0f32; BLOCK_SIZE];
            let mut out_new = vec![0.0f32; BLOCK_SIZE];
            // More blocks than partitions, so the ring wraps.
            for block in 0..(2 * partitions + 3) {
                let input: Vec<f32> = (0..BLOCK_SIZE).map(|_| noise()).collect();
                let gains = [noise().abs(), noise().abs()];
                old.process(&input, &mut out_old, gains);
                new.process(&input, &mut out_new, gains);
                for (i, (&a, &b)) in out_old.iter().zip(&out_new).enumerate() {
                    assert!(
                        (a - b).abs() <= 1e-6 * a.abs().max(1.0),
                        "partitions {partitions} block {block} sample {i}: {a} vs {b}"
                    );
                }
            }
        }
    }

    #[test]
    fn should_match_the_v15_form_with_the_real_fft_and_silence_skip() {
        let mut x = 0x9e37_79b9_u32;
        let mut noise = move || {
            x = x.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (x >> 8) as f32 / (1u32 << 23) as f32 - 1.0
        };
        let mut worst = 0.0f32;
        for partitions in [1usize, 2, 5, 9] {
            let ir: Vec<f32> = (0..partitions * FFT_SIZE).map(|_| noise() * 0.05).collect();
            let desc = make_desc(CONVOLUTION, BLOCK_SIZE as u32, 1, &ir);
            let mut old = ConvolutionState::from_desc_mode(&desc, false, false, false).expect("V1.5 form");
            let mut forms: Vec<ConvolutionState> = [(true, false), (false, true), (true, true)]
                .iter()
                .map(|&(real, skip)| ConvolutionState::from_desc_mode(&desc, true, real, skip).expect("split form"))
                .collect();
            let mut out_old = vec![0.0f32; BLOCK_SIZE];
            let mut out_new = vec![0.0f32; BLOCK_SIZE];
            // Sound, then silence longer than the ring (the output goes
            // quiet), then sound again; and single silent blocks.
            let silent = |block: usize| (5..5 + partitions + 2).contains(&block) || block % 4 == 3;
            for block in 0..(3 * partitions + 12) {
                let input: Vec<f32> =
                    (0..BLOCK_SIZE).map(|_| if silent(block) { 0.0 } else { noise() }).collect();
                let gains = [noise().abs(), noise().abs()];
                old.process(&input, &mut out_old, gains);
                for (f, form) in forms.iter_mut().enumerate() {
                    form.process(&input, &mut out_new, gains);
                    for (i, (&a, &b)) in out_old.iter().zip(&out_new).enumerate() {
                        let err = (a - b).abs() / a.abs().max(1.0);
                        worst = worst.max(err);
                        assert!(err <= 1e-6, "form {f} partitions {partitions} block {block} sample {i}: {a} vs {b}");
                    }
                }
            }
        }
        eprintln!("largest relative difference from V1.5: {worst:e}");
    }

    /// `cargo test --release -p bogdy-hle dsp_forms_timing -- --ignored --nocapture`
    #[test]
    #[ignore = "timing, by hand"]
    fn dsp_forms_timing() {
        let ir: Vec<f32> = (0..8 * FFT_SIZE).map(|i| ((i * 7919) % 1000) as f32 * 1e-4).collect();
        let desc = make_desc(CONVOLUTION, BLOCK_SIZE as u32, 1, &ir);
        let input: Vec<f32> = (0..BLOCK_SIZE).map(|i| ((i * 31) % 200) as f32 * 0.01 - 1.0).collect();
        let mut out = vec![0.0f32; BLOCK_SIZE];
        for (name, soa, real) in [("v15", false, false), ("soa", true, false), ("soa+real", true, true)] {
            let mut c = ConvolutionState::from_desc_mode(&desc, soa, real, false).expect("form");
            let t = std::time::Instant::now();
            for _ in 0..4000 {
                c.process(std::hint::black_box(&input), &mut out, [1.0, 1.0]);
            }
            eprintln!("{name}: {:.1} us a block (8 partitions)", t.elapsed().as_secs_f64() * 1e6 / 4000.0);
        }
        let (mut zr, mut zi) = (Box::new([0.0f32; HALF_FFT]), Box::new([0.0f32; HALF_FFT]));
        let (mut re, mut im) = (Box::new([0.0f32; HALF_BINS]), Box::new([0.0f32; HALF_BINS]));
        let t = std::time::Instant::now();
        for _ in 0..4000 {
            forward_real(std::hint::black_box(&input), &mut zr, &mut zi, &mut re, &mut im);
        }
        eprintln!("forward_real: {:.2} us", t.elapsed().as_secs_f64() * 1e6 / 4000.0);
        let t = std::time::Instant::now();
        for _ in 0..4000 {
            inverse_real(std::hint::black_box(&re), &im, &mut zr, &mut zi);
        }
        eprintln!("inverse_real: {:.2} us", t.elapsed().as_secs_f64() * 1e6 / 4000.0);
        let mut buf = Box::new([Complex::ZERO; FFT_SIZE]);
        let t = std::time::Instant::now();
        for _ in 0..4000 {
            fft(std::hint::black_box(&mut buf), false);
        }
        eprintln!("complex fft 2048: {:.2} us", t.elapsed().as_secs_f64() * 1e6 / 4000.0);
    }

    #[test]
    fn should_give_the_same_spectrum_as_the_complex_fft() {
        let mut x = 0x0bad_cafe_u32;
        let mut noise = move || {
            x = x.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (x >> 8) as f32 / (1u32 << 23) as f32 - 1.0
        };
        let input: Vec<f32> = (0..BLOCK_SIZE).map(|_| noise()).collect();
        let mut buf = Box::new([Complex::ZERO; FFT_SIZE]);
        for i in 0..BLOCK_SIZE {
            buf[i].re = input[i];
        }
        fft(&mut buf, false);
        let (mut zr, mut zi) = (Box::new([0.0f32; HALF_FFT]), Box::new([0.0f32; HALF_FFT]));
        let (mut re, mut im) = (Box::new([0.0f32; HALF_BINS]), Box::new([0.0f32; HALF_BINS]));
        forward_real(&input, &mut zr, &mut zi, &mut re, &mut im);
        for b in 0..HALF_BINS {
            // Bins are sums of 1024 samples in [-1, 1): an f32 rounding of
            // some 1e-5 on magnitudes of tens.
            assert!((buf[b].re - re[b]).abs() < 1e-4 && (buf[b].im - im[b]).abs() < 1e-4, "bin {b}");
        }
    }

    #[test]
    fn ir_sentinel_skips_final_partition() {
        let mut ir = vec![0.0f32; 2 * FFT_SIZE];
        ir[FFT_SIZE] = f32::from_bits(IR_SENTINEL);
        ir[FFT_SIZE + 2 * 4] = 1.0;

        let desc = make_desc(CONVOLUTION, BLOCK_SIZE as u32, 1, &ir);
        let mut conv = ConvolutionState::from_desc(&desc).expect("1 valid partition remains");
        assert_eq!(conv.num_partitions, 1);

        let mut impulse = vec![0.0f32; BLOCK_SIZE];
        impulse[0] = 1.0;
        let zeros = vec![0.0f32; BLOCK_SIZE];
        let mut output = vec![1.0f32; BLOCK_SIZE];

        conv.process(&impulse, &mut output, [1.0, 1.0]);
        assert!(output.iter().all(|&s| s.abs() < 1e-6));

        conv.process(&zeros, &mut output, [1.0, 1.0]);
        assert!(output.iter().all(|&s| s.abs() < 1e-6));

        let mut only_sentinel = vec![0.0f32; FFT_SIZE];
        only_sentinel[0] = f32::from_bits(IR_SENTINEL);
        let empty_desc = make_desc(CONVOLUTION, BLOCK_SIZE as u32, 1, &only_sentinel);
        assert!(ConvolutionState::from_desc(&empty_desc).is_none());
    }

    #[test]
    fn spectrum_ring_delays_by_partition() {
        let mut ir = vec![0.0f32; 2 * FFT_SIZE];
        ir[FFT_SIZE + 2 * 4] = 1.0;

        let desc = make_desc(CONVOLUTION, BLOCK_SIZE as u32, 1, &ir);
        let mut conv = ConvolutionState::from_desc(&desc).expect("2-partition convolution");

        let mut impulse = vec![0.0f32; BLOCK_SIZE];
        impulse[0] = 1.0;
        let zeros = vec![0.0f32; BLOCK_SIZE];
        let mut output = vec![0.0f32; BLOCK_SIZE];

        conv.process(&impulse, &mut output, [1.0, 1.0]);
        assert!(output.iter().all(|&s| s.abs() < 1e-6));

        conv.process(&zeros, &mut output, [1.0, 1.0]);
        for (i, &sample) in output.iter().enumerate() {
            let n = (BLOCK_SIZE + i) as f32;
            let expected =
                2.0 * (2.0 * std::f32::consts::PI * 4.0 * n / FFT_SIZE as f32).cos() * IFFT_SCALE;
            assert!(
                (sample - expected).abs() < 1e-5,
                "delayed sample {i}: got {sample}, expected {expected}"
            );
        }

        conv.process(&zeros, &mut output, [1.0, 1.0]);
        assert!(output.iter().all(|&s| s.abs() < 1e-6));
    }

    #[test]
    fn unsupported_modes_output_silence_and_publish_completion() {
        let mut dsp_mem = vec![0u8; 0x1_0000];
        let mut dsp = std::ptr::null_mut();
        let hr = XDspConnectWithMaximumStreamLimit(
            dsp_mem.as_mut_ptr().cast(),
            dsp_mem.len() as u32,
            1,
            4,
            2,
            &mut dsp,
        );
        assert_eq!(hr, S_OK);
        assert!(!dsp.is_null());

        for (kind, channels) in [(CONVOLUTION, 2), (2, 1)] {
            let desc = make_desc(kind, BLOCK_SIZE as u32, channels, &[]);
            let mut status_ptr = std::ptr::null();
            let mut stream = std::ptr::null_mut();
            assert_eq!(
                XDspActivate(dsp, &desc, &mut status_ptr, &mut stream),
                S_OK
            );
            assert!(!status_ptr.is_null());
            assert!(!stream.is_null());

            let samples = BLOCK_SIZE * channels as usize;
            let input = vec![1.0f32; samples];
            let mut output = vec![1.0f32; samples];
            let cmd = Command {
                gains: [1.0, 1.0],
                input: input.as_ptr(),
                output: output.as_mut_ptr(),
                reserved: 0,
            };
            let mut ticket = 0u32;
            assert_eq!(XDspSubmitCommand(stream, &cmd, &mut ticket), S_OK);
            assert_eq!(ticket, 1);
            assert!(output.iter().all(|&s| s == 0.0));

            // SAFETY: `status_ptr` points to the stream's live status block until deactivation.
            let status = unsafe { &*status_ptr };
            assert_eq!(status.submitted, 1);
            assert_eq!(status.completed, 1);
            assert_eq!(status.result, S_OK);

            assert_eq!(XDspDeactivate(stream), S_OK);
        }

        assert_eq!(XDspDisconnect(dsp), S_OK);
    }
}
