//! v1.4 CPU switches of the submit path, read once.
//!
//! `BOGDY_LEAN_STEPS` (default off since V1.4 cb145f64; `1`/`on` turns it on): the
//! per-step and per-job overheads of a submission that cost atomics, hash
//! lookups and allocations without changing what is done:
//! - `Host::run_deferred` asks the submission plan (`PLANNED`, a
//!   thread-local map) once whether it holds anything, not once per copy,
//!   fill and refresh step (about 14,000 a frame);
//! - `shadow::wide` hands the caller's jobs to the kept threads as they are,
//!   counted down by an atomic per call, instead of boxing each job again
//!   with a clone of a shared `Arc` and a mutex taken per job;
//! - the submission's one write-watch asking gathers its spans in the
//!   layer's own pointer hasher, not SipHash.
//!
//! Same jobs, same order of the steps, same ranges: only bookkeeping is
//! cheaper.

use std::sync::OnceLock;

pub(crate) fn on_off(asked: Option<&str>, default: bool) -> bool {
    match asked.map(|v| v.trim().to_ascii_lowercase()).as_deref() {
        Some("0" | "off" | "false" | "no") => false,
        Some("1" | "on" | "true" | "yes") => true,
        _ => default,
    }
}

/// `BOGDY_LEAN_STEPS` (default off).
pub(crate) fn steps() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| on_off(bogdy_core::switches::var("BOGDY_LEAN_STEPS").as_deref(), false))
}

/// `BOGDY_FTZ=1` (v1.4, opt-in: 15 min of play showed no visual change, but no
/// measured gain either): the layer's own frame threads (relay,
/// helper, lander, value watcher, wide refresh workers, texture thread,
/// pacer) run with denormal results flushed to zero and denormal inputs
/// read as zero (MXCSR FTZ, bit 15, and DAZ, bit 6), so float work on them
/// never takes the slow microcoded path for denormals. Never the title's
/// threads, the submitting thread (the title's own), or the pipeline
/// compilers: their results could change. Their priority is set apart
/// (`BOGDY_RECORD_PRIORITY`, above normal by default).
pub(crate) fn ftz() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| on_off(bogdy_core::switches::var("BOGDY_FTZ").as_deref(), false))
}

/// MXCSR flush-to-zero.
const MXCSR_FTZ: u32 = 1 << 15;
/// MXCSR denormals-are-zero.
const MXCSR_DAZ: u32 = 1 << 6;

/// The calling thread's MXCSR.
#[cfg(target_arch = "x86_64")]
fn mxcsr() -> u32 {
    let mut csr = 0u32;
    // SAFETY: stores the calling thread's MXCSR into a local.
    unsafe { std::arch::asm!("stmxcsr [{p}]", p = in(reg) &raw mut csr, options(nostack, preserves_flags)) };
    csr
}

/// Sets FTZ and DAZ on the calling thread (x86-64 only).
pub(crate) fn flush_denormals_here() {
    #[cfg(target_arch = "x86_64")]
    {
        let csr = mxcsr() | MXCSR_FTZ | MXCSR_DAZ;
        // SAFETY: loads the calling thread's MXCSR with only FTZ and DAZ
        // added to what it held; every SSE CPU of x86-64 has both bits.
        unsafe { std::arch::asm!("ldmxcsr [{p}]", p = in(reg) &raw const csr, options(nostack, preserves_flags, readonly)) };
    }
}

/// Called first by each of the layer's frame threads: [`flush_denormals_here`]
/// with `BOGDY_FTZ=1`.
pub(crate) fn frame_thread_fp() {
    if ftz() {
        flush_denormals_here();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(target_arch = "x86_64")]
    #[test]
    fn should_flush_denormals_on_the_calling_thread_only() {
        let before = mxcsr();
        let on = std::thread::spawn(|| {
            flush_denormals_here();
            let tiny = std::hint::black_box(f32::MIN_POSITIVE);
            (mxcsr(), std::hint::black_box(tiny / 2.0))
        })
        .join()
        .unwrap();
        assert_eq!(on.0 & (MXCSR_FTZ | MXCSR_DAZ), MXCSR_FTZ | MXCSR_DAZ);
        assert_eq!(on.1, 0.0);
        // This thread is untouched.
        assert_eq!(mxcsr(), before);
    }

    #[test]
    fn should_read_on_off_words_with_default() {
        assert!(on_off(None, true));
        assert!(!on_off(None, false));
        assert!(!on_off(Some(" 0 "), true));
        assert!(!on_off(Some("OFF"), true));
        assert!(on_off(Some("1"), false));
        assert!(on_off(Some("garbage"), true));
    }
}
