//! The console's audio DSP (`chad.dll`): streams that convolve blocks of
//! float samples with an impulse response (reverb), or run other block
//! transforms, on a coprocessor.
//!
//! A title connects once with a memory block for the DSP, activates
//! streams, and submits one command per block (gains, an input and an
//! output buffer). Activation hands back a status block whose second word is
//! the ticket of the last completed command and whose fourth is its result;
//! the title checks it one block later and treats a late command as an
//! overrun. Commands complete when submitted here, unless `BOGDY_DSP_ASYNC=1`
//! hands convolution blocks to our own threads, where they complete.
//!
//! Mono 1024-sample convolution streams are computed on the CPU using
//! partitioned frequency-domain convolution with a 2048-point radix-2 FFT.
//! Unsupported stream kinds, channel counts, or block sizes output silence.
#![allow(non_snake_case)]
#![allow(clippy::not_unsafe_ptr_arg_deref)]

use std::cell::UnsafeCell;
use std::ffi::c_void;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering, fence};
use std::sync::mpsc::{Sender, channel};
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
    /// Written by whichever thread completes a block, read by the title.
    status: Box<UnsafeCell<Status>>,
    /// Which of our DSP threads runs this stream's blocks (all of them, so
    /// they run in order).
    id: u32,
    /// Convolved on our DSP threads ([`dsp_async`]); tests switch it per stream.
    asynchronous: bool,
    /// Blocks handed to our threads and not yet completed: deactivating
    /// waits for them, and a submission waits while there are [`MAX_IN_FLIGHT`].
    in_flight: AtomicU32,
    /// The most blocks ever in flight at once (read by the tests).
    peak_in_flight: AtomicU32,
    /// Output byte ranges `(ticket, start, end)` of blocks still on our
    /// threads: a new block whose input overlaps one waits for it, so its
    /// input copy never reads samples still being written.
    active_outputs: Mutex<Vec<(u32, usize, usize)>>,
    convolution: Mutex<Option<ConvolutionState>>,
    /// Input copies kept for reuse (at most [`SPARE_KEPT`]).
    spare: Mutex<Vec<Vec<f32>>>,
}

/// `BOGDY_DSP_ASYNC=1` (default off = V1.8: convolution on the title's
/// thread when submitted): a convolution block is copied and convolved on
/// one of our own threads, the same thread for every block of a stream, and
/// completes there. The title reads `completed` one block later, so it sees
/// the same samples (unit test: bit for bit). The DSP half of the idea of
/// pull request 3858 upstream, with the input/output overlap wait of the
/// MiniXS build.
fn dsp_async() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let on = parse_on(std::env::var("BOGDY_DSP_ASYNC").ok().as_deref());
        if on {
            tracing::info!(threads = dsp_threads(), "audio DSP: convolution on our own threads (BOGDY_DSP_ASYNC=1)");
        }
        on
    })
}

fn parse_on(value: Option<&str>) -> bool {
    value.is_some_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "on" | "true" | "yes"))
}

/// `BOGDY_DSP_THREADS` (1 to 4, default 2): our DSP threads for [`dsp_async`].
fn dsp_threads() -> usize {
    static N: OnceLock<usize> = OnceLock::new();
    *N.get_or_init(|| parse_dsp_threads(std::env::var("BOGDY_DSP_THREADS").ok().as_deref()))
}

fn parse_dsp_threads(value: Option<&str>) -> usize {
    value.and_then(|v| v.trim().parse::<usize>().ok()).map_or(2, |n| n.clamp(1, 4))
}

/// A stream's blocks queued or running on our threads at most: one running
/// and the next behind it. A submission past that waits on the title's
/// thread for the oldest to finish, so work and input copies stay bounded.
const MAX_IN_FLIGHT: u32 = 2;

/// Input copies a stream keeps for reuse.
const SPARE_KEPT: usize = 2;

/// Blocks submitted while the stream's block before was still running.
static LATE: AtomicU64 = AtomicU64::new(0);
/// Submissions that waited for room or for an overlapping output.
static FULL: AtomicU64 = AtomicU64::new(0);

/// `E_FAIL`: a block that panicked.
const E_FAIL: HRESULT = 0x8000_4005_u32 as i32;

fn ranges_overlap(a: (usize, usize), b: (usize, usize)) -> bool {
    a.0 < b.1 && b.0 < a.1
}

/// Short spin, then yield: the waits below are bounded by at most
/// [`MAX_IN_FLIGHT`] blocks of one stream on our threads.
fn backoff(spins: &mut u32) {
    *spins += 1;
    if *spins < 64 {
        std::hint::spin_loop();
    } else {
        std::thread::yield_now();
    }
}

fn said_full(spins: u32) {
    if spins > 0 && FULL.fetch_add(1, Ordering::Relaxed) == 0 {
        tracing::warn!("audio DSP: a block waited for the stream's blocks on our threads (said once)");
    }
}

/// Waits until `s` has room for one more block on our threads, and until no
/// block still running there writes the bytes `input` reads.
fn wait_for_room(s: &Stream, input: Option<(usize, usize)>) {
    let mut spins = 0u32;
    while s.in_flight.load(Ordering::Acquire) >= MAX_IN_FLIGHT {
        backoff(&mut spins);
    }
    if let Some(range) = input
        && s.in_flight.load(Ordering::Acquire) != 0
    {
        loop {
            let overlaps = s
                .active_outputs
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .iter()
                .any(|&(_, a, b)| ranges_overlap(range, (a, b)));
            if !overlaps {
                break;
            }
            backoff(&mut spins);
        }
    }
    said_full(spins);
}

/// Waits until `count` is 0, sleeping between looks, with no time limit:
/// the counted blocks write into the title's buffers, which the title may
/// free once the caller returns. Every block is bounded work and is counted
/// out even when it panics.
fn wait_until_none(count: &AtomicU32) {
    let since = std::time::Instant::now();
    let mut said = false;
    while count.load(Ordering::Acquire) != 0 {
        if !said && since.elapsed() > std::time::Duration::from_secs(5) {
            said = true;
            tracing::error!(left = count.load(Ordering::Relaxed), "audio DSP: deactivate still waiting after 5 s for our threads");
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
}

struct Job {
    stream: *const Stream,
    /// The input copied (on our threads), or else the title's own.
    input: Option<Vec<f32>>,
    title_input: *const f32,
    gains: [f32; 2],
    output: *mut f32,
    ticket: u32,
}

// SAFETY: the stream outlives its blocks (deactivation waits for them), and
// `output` is the title's buffer for this block, untouched by the title until
// `completed` reaches `ticket`.
unsafe impl Send for Job {}

/// Our DSP threads, started on first use.
fn workers() -> &'static [Mutex<Sender<Job>>] {
    static WORKERS: OnceLock<Vec<Mutex<Sender<Job>>>> = OnceLock::new();
    WORKERS.get_or_init(|| {
        (0..dsp_threads())
            .filter_map(|i| {
                let (tx, rx) = channel::<Job>();
                let spawned = std::thread::Builder::new().name(format!("bogdy-dsp-{i}")).spawn(move || {
                    // The title's float mode (BOGDY_DENORMALS), as when convolved on its thread.
                    super::placement::console_float_mode();
                    #[cfg(windows)]
                    {
                        use windows_sys::Win32::System::Threading::{
                            GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_HIGHEST,
                        };
                        // SAFETY: this thread's own pseudo handle.
                        unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST) };
                    }
                    while let Ok(job) = rx.recv() {
                        run(job);
                    }
                });
                match spawned {
                    Ok(_) => Some(Mutex::new(tx)),
                    Err(e) => {
                        tracing::warn!(error = %e, "audio DSP: thread not started");
                        None
                    }
                }
            })
            .collect()
    })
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
    if dsp_async() {
        // SAFETY: made by `XDspConnectWithMaximumStreamLimit`; disconnected once.
        let active = *unsafe { &*dsp }.active.lock().unwrap_or_else(|e| e.into_inner());
        if active != 0 {
            // Its streams point at it and count it down when deactivated
            // (after their blocks on our threads): kept, a few bytes leak.
            tracing::warn!(active, "audio DSP: disconnected with streams still active; the connection is kept for them");
            return S_OK;
        }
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
    static IDS: AtomicU32 = AtomicU32::new(0);
    let convolution = ConvolutionState::from_desc(desc);
    let new = Box::new(Stream {
        dsp,
        frames: desc.frames,
        channels: desc.channels,
        status: Box::new(UnsafeCell::new(Status {
            submitted: 0,
            completed: 0,
            reserved: 0,
            result: S_OK,
        })),
        id: IDS.fetch_add(1, Ordering::Relaxed),
        asynchronous: convolution.is_some() && dsp_async(),
        in_flight: AtomicU32::new(0),
        peak_in_flight: AtomicU32::new(0),
        active_outputs: Mutex::new(Vec::new()),
        convolution: Mutex::new(convolution),
        spare: Mutex::new(Vec::new()),
    });
    // SAFETY: checked non-null.
    unsafe {
        status.write(new.status.get().cast_const());
        stream.write(Box::into_raw(new));
    }
    S_OK
}

pub extern "system" fn XDspDeactivate(stream: *mut Stream) -> HRESULT {
    if stream.is_null() {
        return E_INVALIDARG;
    }
    // Blocks still on our threads use the stream and write the title's
    // output buffers: wait for every one before the title may free them.
    // SAFETY: made by `XDspActivate`, not yet deactivated.
    wait_until_none(unsafe { &(*stream).in_flight });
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
    // SAFETY: a stream from `XDspActivate`, the title's command. Shared:
    // one of our threads may still be finishing the block before.
    let (s, command) = unsafe { (&*stream, &*command) };
    if s.asynchronous {
        return submit_async(s, command, ticket);
    }
    if !command.output.is_null() {
        let mut convolution = s.convolution.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(conv) = convolution.as_mut()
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
            let samples = (s.frames * s.channels) as usize;
            // SAFETY: the title's output buffer holds one block of the stream.
            unsafe { std::ptr::write_bytes(command.output, 0, samples) };
        }
    }
    let status = s.status.get();
    // SAFETY: the status block is read by title code on other threads; the
    // release fence ensures output samples are visible before `completed`.
    // Only the submitting thread writes it on this path.
    let next = unsafe {
        let next = std::ptr::read_volatile(&raw const (*status).submitted).wrapping_add(1);
        std::ptr::write_volatile(&raw mut (*status).submitted, next);
        std::ptr::write_volatile(&raw mut (*status).result, S_OK);
        fence(Ordering::Release);
        std::ptr::write_volatile(&raw mut (*status).completed, next);
        next
    };
    if !ticket.is_null() {
        // SAFETY: optional out parameter.
        unsafe { ticket.write(next) };
    }
    S_OK
}

/// [`XDspSubmitCommand`] for a stream convolved on our threads
/// ([`dsp_async`]): the input is copied now (the title may reuse its buffer,
/// or pass the output as the input), and the block completes on our thread.
fn submit_async(s: &Stream, command: &Command, ticket: *mut u32) -> HRESULT {
    let status = s.status.get();
    // SAFETY: only the submitting thread writes `submitted`.
    let next = unsafe { std::ptr::read_volatile(&raw const (*status).submitted) }.wrapping_add(1);
    let convolved = !command.output.is_null() && !command.input.is_null() && convolve_on();
    let bytes = BLOCK_SIZE * std::mem::size_of::<f32>();
    let input_range = convolved.then(|| (command.input as usize, (command.input as usize).saturating_add(bytes)));
    // Room first, so a burst holds no more input copies than blocks in flight;
    // and no input read while an earlier block still writes it.
    wait_for_room(s, input_range);
    let input = convolved.then(|| {
        // SAFETY: a convolution stream's input is one `BLOCK_SIZE` block, not
        // written by any block still on our threads (waited for above).
        let raw = unsafe { std::slice::from_raw_parts(command.input, BLOCK_SIZE) };
        let mut block = s.spare.lock().unwrap_or_else(|e| e.into_inner()).pop().unwrap_or_default();
        block.clear();
        block.extend_from_slice(raw);
        block
    });
    let gain = dsp_gain();
    let job = Job {
        stream: s,
        input,
        title_input: std::ptr::null(),
        gains: command.gains.map(|g| g * gain),
        output: command.output,
        ticket: next,
    };
    // SAFETY: the status block is read by title code on other threads.
    unsafe { std::ptr::write_volatile(&raw mut (*status).submitted, next) };
    if !ticket.is_null() {
        // SAFETY: optional out parameter.
        unsafe { ticket.write(next) };
    }
    if !command.output.is_null() {
        let start = command.output as usize;
        s.active_outputs.lock().unwrap_or_else(|e| e.into_inner()).push((next, start, start.saturating_add(bytes)));
    }
    // Only the submitting thread adds, so the room waited for is still there.
    let before = s.in_flight.fetch_add(1, Ordering::AcqRel);
    s.peak_in_flight.fetch_max(before + 1, Ordering::Relaxed);
    if before != 0 && LATE.fetch_add(1, Ordering::Relaxed) < 5 {
        // Timing, not a fault: the title reads `completed` one block later.
        tracing::debug!(ticket = next, "audio DSP: a block submitted while the stream's one before still runs on our threads");
    }
    let workers = workers();
    if workers.is_empty() {
        run(job);
        return S_OK;
    }
    let sent = workers[s.id as usize % workers.len()].lock().unwrap_or_else(|e| e.into_inner()).send(job);
    if let Err(back) = sent {
        run(back.0);
    }
    S_OK
}

/// Runs one block handed to our threads and publishes its completion.
fn run(job: Job) {
    let Job { stream, input, title_input, gains, output, ticket } = job;
    // SAFETY: the stream outlives its blocks (deactivation waits).
    let s = unsafe { &*stream };
    let mut result = S_OK;
    if !output.is_null() {
        let mut convolution = s.convolution.lock().unwrap_or_else(|e| e.into_inner());
        let given = match input.as_deref() {
            Some(copied) => Some(copied),
            // SAFETY: the title's input block, still in place (tests only).
            None if !title_input.is_null() => Some(unsafe { std::slice::from_raw_parts(title_input, BLOCK_SIZE) }),
            None => None,
        };
        match (convolution.as_mut(), given) {
            (Some(conv), Some(input)) => {
                // SAFETY: mono 1024-sample convolution stream; the title's
                // output holds one `BLOCK_SIZE` block.
                let out = unsafe { std::slice::from_raw_parts_mut(output, BLOCK_SIZE) };
                // A panic fails the block (silence) and turns the stream's
                // convolution off; its completion is still published and
                // counted out below, so no deactivate waits for it forever.
                let ran = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    if reverb_bypass() {
                        dry_passthrough(input, out, gains);
                    } else {
                        conv.process(input, out, gains);
                    }
                }));
                if ran.is_err() {
                    tracing::error!("audio DSP: a block panicked; it is silent and its stream's convolution is off");
                    out.fill(0.0);
                    *convolution = None;
                    result = E_FAIL;
                }
            }
            _ => {
                let samples = (s.frames * s.channels) as usize;
                // SAFETY: the title's output buffer holds one block of the stream.
                unsafe { std::ptr::write_bytes(output, 0, samples) };
            }
        }
    }
    if let Some(block) = input {
        let mut spare = s.spare.lock().unwrap_or_else(|e| e.into_inner());
        if spare.len() < SPARE_KEPT {
            spare.push(block);
        }
    }
    if !output.is_null() {
        s.active_outputs.lock().unwrap_or_else(|e| e.into_inner()).retain(|&(t, _, _)| t != ticket);
    }
    let status = s.status.get();
    // SAFETY: the status block is read by title code on other threads; the
    // release fence makes the output samples visible before `completed`.
    // Blocks of one stream run in order on one thread, so `completed` grows.
    unsafe {
        std::ptr::write_volatile(&raw mut (*status).result, result);
        fence(Ordering::Release);
        std::ptr::write_volatile(&raw mut (*status).completed, ticket);
    }
    s.in_flight.fetch_sub(1, Ordering::Release);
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

    /// Runs `blocks` blocks through a fresh stream, inline or on our threads;
    /// `in_place`: the output over the input, as the title can pass it;
    /// `burst`: every block submitted before waiting for any.
    fn run_stream(ir: &[f32], blocks: usize, on_threads: bool, in_place: bool, burst: bool) -> (Vec<f32>, u32) {
        let mut base = vec![0u8; 0x10_0000];
        let mut dsp = std::ptr::null_mut();
        assert_eq!(XDspConnectWithMaximumStreamLimit(base.as_mut_ptr().cast(), 0x10_0000, 24, 8, 2, &mut dsp), S_OK);
        let desc = make_desc(CONVOLUTION, BLOCK_SIZE as u32, 1, ir);
        let (mut status, mut stream) = (std::ptr::null(), std::ptr::null_mut());
        assert_eq!(XDspActivate(dsp, &desc, &mut status, &mut stream), S_OK);
        // SAFETY: just activated, nothing submitted.
        unsafe { (*stream).asynchronous = on_threads };
        let input = |b: usize| -> Vec<f32> {
            (0..BLOCK_SIZE)
                .map(|i| (((i + 13 * b) * 7919 % 211) as f32 / 211.0 - 0.5) * if b % 9 == 4 { 0.0 } else { 1.0 })
                .collect()
        };
        let mut ins: Vec<Vec<f32>> = (0..blocks).map(input).collect();
        let mut outs: Vec<Vec<f32>> = (0..blocks).map(|_| vec![0.0; BLOCK_SIZE]).collect();
        for b in 0..blocks {
            let output = if in_place { ins[b].as_mut_ptr() } else { outs[b].as_mut_ptr() };
            let command = Command {
                gains: [(b % 3) as f32 / 2.0, ((b + 1) % 3) as f32 / 2.0],
                input: ins[b].as_ptr(),
                output,
                reserved: 0,
            };
            let mut ticket = 0;
            assert_eq!(XDspSubmitCommand(stream, &command, &mut ticket), S_OK);
            assert_eq!(ticket, b as u32 + 1);
            if !burst {
                let since = std::time::Instant::now();
                // SAFETY: the stream's live status block.
                while unsafe { std::ptr::read_volatile(&raw const (*status).completed) } != ticket {
                    assert!(since.elapsed().as_secs() < 10, "block {b} never completed");
                    std::thread::yield_now();
                }
            }
        }
        let since = std::time::Instant::now();
        // SAFETY: the stream's live status block.
        while unsafe { std::ptr::read_volatile(&raw const (*status).completed) } != blocks as u32 {
            assert!(since.elapsed().as_secs() < 30, "the blocks never completed");
            std::thread::yield_now();
        }
        fence(Ordering::Acquire);
        // SAFETY: live until deactivated below.
        let peak = unsafe { &*stream }.peak_in_flight.load(Ordering::Relaxed);
        assert_eq!(XDspDeactivate(stream), S_OK);
        assert_eq!(XDspDisconnect(dsp), S_OK);
        let all = if in_place { ins.concat() } else { outs.concat() };
        assert!(all.iter().any(|v| v.abs() > 1e-4), "silent");
        (all, peak)
    }

    fn decaying_ir(partitions: usize) -> Vec<f32> {
        (0..partitions * FFT_SIZE)
            .map(|i| ((i * 37 % 101) as f32 / 101.0 - 0.5) * (-(i as f32) / 4000.0).exp())
            .collect()
    }

    fn same_bits(a: &[f32], b: &[f32]) -> bool {
        a.iter().map(|v| v.to_bits()).eq(b.iter().map(|v| v.to_bits()))
    }

    #[test]
    fn should_convolve_the_same_samples_when_blocks_run_on_our_threads() {
        let ir = decaying_ir(8);
        for in_place in [false, true] {
            let (inline, _) = run_stream(&ir, 40, false, in_place, false);
            let (threads, _) = run_stream(&ir, 40, true, in_place, false);
            assert!(same_bits(&inline, &threads), "differs on our threads (in place {in_place})");
        }
    }

    #[test]
    fn should_stay_bounded_and_in_order_when_the_title_submits_a_burst() {
        let ir = decaying_ir(64);
        let (inline, _) = run_stream(&ir, 16, false, false, true);
        let (threads, peak) = run_stream(&ir, 16, true, false, true);
        assert!(peak <= MAX_IN_FLIGHT, "{peak} blocks in flight at once");
        assert!(same_bits(&inline, &threads), "a burst on our threads differs");
    }

    #[test]
    fn should_parse_dsp_async_switches_off_by_default() {
        assert!(!parse_on(None));
        assert!(!parse_on(Some("0")));
        assert!(parse_on(Some(" 1 ")));
        assert_eq!(parse_dsp_threads(None), 2);
        assert_eq!(parse_dsp_threads(Some("9")), 4);
        assert_eq!(parse_dsp_threads(Some("0")), 1);
        assert_eq!(parse_dsp_threads(Some("x")), 2);
    }
}
