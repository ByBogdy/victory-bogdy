//! The console's audio DSP (`chad.dll`): streams that convolve blocks of
//! float samples with an impulse response (reverb), or run other block
//! transforms, on a coprocessor.
//!
//! A title connects once with a memory block for the DSP, activates
//! streams, and submits one command per block (gains, an input and an
//! output buffer). Activation hands back a status block whose second word is
//! the ticket of the last completed command and whose fourth is its result;
//! the title checks it one block later and treats a late command as an
//! overrun. Commands complete when submitted here, unless
//! `VICTORY_DSP_ASYNC=1` (off by default; `VICTORY_DSP_THREADS`, 2): then
//! computed convolutions run on our own threads and complete there, as on
//! the console's DSP beside its CPU. A stream's blocks run on one thread in
//! order; the input is copied at submit (it may be the output block);
//! deactivation waits for blocks in flight.
//!
//! Mono convolutions of 1024-frame blocks, the only kind the title has been
//! seen to use, are computed here ([`convolve`]): reverb, and the speakers in
//! the world (TVs, phone calls), whose sound goes through the DSP alone.
//! `VICTORY_DSP_CONVOLVE=0` turns that off.
// shortcut: stereo and 512-frame convolutions and the other block transforms
// are not computed; their outputs are zeros.
#![allow(non_snake_case)]
#![allow(clippy::not_unsafe_ptr_arg_deref)]

use std::cell::UnsafeCell;
use std::ffi::c_void;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Condvar, Mutex, OnceLock};

use super::xasync::E_INVALIDARG;
use super::xgameruntime::{HRESULT, S_OK};
use crate::{HleModule, hle_export};

mod convolve;

/// Whether mono convolutions are computed (`VICTORY_DSP_CONVOLVE=0`: not).
fn convolve_on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("VICTORY_DSP_CONVOLVE").is_none_or(|v| v != "0"))
}

/// What the computed convolutions are scaled by: `VICTORY_DSP_GAIN`, else 2.
/// The hardware's own scaling is not known. With the textbook 1/2048 of the
/// inverse FFT, TVs and phone calls sounded quiet next to the rest of the
/// mix; twice that sounded right by ear.
const GAIN: f32 = 2.0;

fn gain() -> f32 {
    static GAIN_SET: std::sync::OnceLock<f32> = std::sync::OnceLock::new();
    *GAIN_SET.get_or_init(|| {
        std::env::var("VICTORY_DSP_GAIN")
            .ok()
            .and_then(|v| v.trim().parse().ok())
            .unwrap_or(GAIN)
    })
}

const E_POINTER: HRESULT = 0x8000_4003_u32 as i32;
const E_OUTOFMEMORY: HRESULT = 0x8007_000E_u32 as i32;

const CONVOLUTION: u32 = 1;
/// Option bits that need a stereo stream, and one convolution refuses.
const STEREO_OPTIONS: u32 = 2 | 8;
const NOT_FOR_CONVOLUTION: u32 = 4;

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
    /// Read by the title; `submitted` written by the title's thread,
    /// `completed` and `result` by whichever thread runs the command.
    status: Box<UnsafeCell<Status>>,
    /// Set for a stream whose convolution is computed; locked only by the
    /// one thread running the stream's block.
    convolver: Mutex<Option<convolve::Convolver>>,
    /// Its blocks run on our threads ([`asynchronous`], computed
    /// convolutions only).
    asynchronous: bool,
    /// Which of our threads runs its blocks.
    id: u32,
    /// Blocks sent to our threads and not yet completed.
    in_flight: AtomicU32,
    /// Input copies to reuse, so submitting does not allocate.
    spare: Mutex<Vec<Vec<f32>>>,
}

/// Blocks submitted while the stream's one before still ran on our threads
/// (the title sees those late: an overrun).
static LATE: AtomicU64 = AtomicU64::new(0);

/// `VICTORY_DSP_ASYNC` (off unless `1`): computed convolutions run on our
/// own threads instead of the title's mixer thread. Never in unit tests,
/// which switch a stream over themselves.
fn asynchronous() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let on = !cfg!(test) && std::env::var("VICTORY_DSP_ASYNC").is_ok_and(|v| v.trim() == "1");
        if on {
            tracing::info!(
                threads = threads(),
                "audio DSP: convolution on our own threads (VICTORY_DSP_ASYNC)"
            );
        }
        on
    })
}

/// `VICTORY_DSP_THREADS` (2, 1..=8).
fn threads() -> usize {
    std::env::var("VICTORY_DSP_THREADS")
        .ok()
        .and_then(|v| v.trim().parse::<usize>().ok())
        .map_or(2, |n| n.clamp(1, 8))
}

/// One block sent to our threads.
struct Job {
    stream: *const Stream,
    /// A copy of the title's input block.
    input: Vec<f32>,
    output: *mut f32,
    gain: f32,
    ticket: u32,
}

// SAFETY: the stream outlives its blocks in flight (`XDspDeactivate` waits
// for them); the output block is the title's, untouched by it until the
// command completes, as on the console.
unsafe impl Send for Job {}

/// The DSP threads, made at the first asynchronous block; a stream's blocks
/// go to thread `id % threads`, so they run in order.
fn workers() -> &'static [Mutex<Sender<Job>>] {
    static WORKERS: OnceLock<Vec<Mutex<Sender<Job>>>> = OnceLock::new();
    WORKERS.get_or_init(|| {
        (0..threads())
            .map(|i| {
                let (tx, rx) = channel::<Job>();
                std::thread::Builder::new()
                    .name(format!("victory-dsp-{i}"))
                    .spawn(move || {
                        use windows_sys::Win32::System::Threading::{
                            GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_ABOVE_NORMAL,
                        };
                        // Above normal, not highest: on an oversubscribed
                        // CPU highest preempts the submitting and records
                        // threads whenever a block arrives.
                        // SAFETY: our own thread's pseudo handle.
                        unsafe {
                            SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_ABOVE_NORMAL)
                        };
                        while let Ok(job) = rx.recv() {
                            run(job);
                        }
                    })
                    .expect("audio DSP thread");
                Mutex::new(tx)
            })
            .collect()
    })
}

/// Convolves one block on our thread and completes its command.
fn run(job: Job) {
    let Job {
        stream,
        input,
        output,
        gain,
        ticket,
    } = job;
    // SAFETY: see `Job`.
    let s = unsafe { &*stream };
    {
        let mut convolver = s.convolver.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(convolver) = convolver.as_mut() {
            // SAFETY: the title's output buffer holds one block of the stream.
            let out = unsafe { std::slice::from_raw_parts_mut(output, input.len()) };
            convolver.process(&input, out, gain);
        }
    }
    s.spare
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .push(input);
    let status = s.status.get();
    // SAFETY: the status block is read by title code on other threads; the
    // output is written before `completed` says so.
    unsafe {
        std::ptr::write_volatile(&raw mut (*status).result, S_OK);
        std::sync::atomic::fence(Ordering::Release);
        std::ptr::write_volatile(&raw mut (*status).completed, ticket);
    }
    // The count drops under the drain lock, so a waiter that saw it nonzero
    // under the lock is already waiting when we notify. Nothing of the stream
    // is touched after the drop: it may be freed at once.
    let last = {
        let _drain = DRAINED.0.lock().unwrap_or_else(|e| e.into_inner());
        s.in_flight.fetch_sub(1, Ordering::Release) == 1
    };
    if last {
        DRAINED.1.notify_all();
    }
}

/// Signalled when a stream's last block in flight completes: what the
/// title's thread (a block completed at once, deactivation) waits on.
/// Shared by all streams, since a stream may be freed right after its count
/// drops; waiters check their own stream's count again.
static DRAINED: (Mutex<()>, Condvar) = (Mutex::new(()), Condvar::new());

/// Waits until none of the stream's blocks run on our threads; false if
/// they still do after `limit`.
fn wait_drained(in_flight: &AtomicU32, limit: std::time::Duration) -> bool {
    if in_flight.load(Ordering::Acquire) == 0 {
        return true;
    }
    let since = std::time::Instant::now();
    let mut guard = DRAINED.0.lock().unwrap_or_else(|e| e.into_inner());
    while in_flight.load(Ordering::Acquire) != 0 {
        let Some(left) = limit.checked_sub(since.elapsed()) else {
            return false;
        };
        guard = DRAINED
            .1
            .wait_timeout(guard, left)
            .unwrap_or_else(|e| e.into_inner())
            .0;
    }
    true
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
    tracing::info!(
        base_length,
        ir_seconds,
        max_streams,
        max_channels,
        "audio DSP connected"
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
    let (ir, ir_floats) = (desc.ir, desc.ir_floats);
    let convolver = if convolve_on()
        && kind == CONVOLUTION
        && channels == 1
        && frames == 0x400
        && !ir.is_null()
    {
        // SAFETY: the title's description says the impulse response holds this many floats.
        convolve::Convolver::new(unsafe { std::slice::from_raw_parts(ir, ir_floats as usize) })
    } else {
        None
    };
    tracing::debug!(
        kind,
        options,
        frames,
        channels,
        ir_floats,
        computed = convolver.is_some(),
        "audio DSP stream activated"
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
    static ACTIVATIONS: AtomicU32 = AtomicU32::new(0);
    let asynchronous = convolver.is_some() && asynchronous();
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
        convolver: Mutex::new(convolver),
        asynchronous,
        id: ACTIVATIONS.fetch_add(1, Ordering::Relaxed),
        in_flight: AtomicU32::new(0),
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
    // SAFETY: made by `XDspActivate`; deactivated once. Blocks still on our
    // threads read the stream and write the title's output: wait for them.
    let in_flight = unsafe { &(*stream).in_flight };
    if !wait_drained(in_flight, std::time::Duration::from_secs(5)) {
        tracing::warn!(
            "audio DSP: a stream's blocks still running after 5 s; the stream is left in place"
        );
        return S_OK;
    }
    // SAFETY: as above; nothing of it runs any more.
    let stream = unsafe { Box::from_raw(stream) };
    if stream.asynchronous {
        tracing::debug!(
            stream = stream.id,
            late_blocks_all_streams = LATE.load(Ordering::Relaxed),
            "audio DSP stream deactivated"
        );
    }
    // SAFETY: the connection outlives its streams.
    let dsp = unsafe { &*stream.dsp };
    *dsp.active.lock().unwrap_or_else(|e| e.into_inner()) -= 1;
    S_OK
}

/// Sends a computed convolution's block to our threads, which complete it.
fn submit_to_our_threads(s: &Stream, command: &Command, next: u32) {
    let samples = (s.frames * s.channels) as usize;
    let mut input = s
        .spare
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .pop()
        .unwrap_or_default();
    // SAFETY: the title's input block, one block of the stream; copied now,
    // since it may be the output block and the title reuses it.
    input.clear();
    input.extend_from_slice(unsafe { std::slice::from_raw_parts(command.input, samples) });
    let job = Job {
        stream: s,
        input,
        output: command.output,
        gain: command.gains[0] * gain(),
        ticket: next,
    };
    if s.in_flight.fetch_add(1, Ordering::AcqRel) != 0 {
        let late = LATE.fetch_add(1, Ordering::Relaxed);
        if late < 5 {
            tracing::warn!(
                ticket = next,
                "audio DSP: a block submitted while the stream's one before still runs on our threads (the title sees it late)"
            );
        }
    }
    let workers = workers();
    let sent = workers[s.id as usize % workers.len()]
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .send(job);
    if let Err(back) = sent {
        run(back.0);
    }
}

/// Completes the command at once: its output block is the convolution where
/// it is computed, silence otherwise; with `VICTORY_DSP_ASYNC=1` computed
/// convolutions complete on our threads instead.
pub extern "system" fn XDspSubmitCommand(
    stream: *mut Stream,
    command: *const Command,
    ticket: *mut u32,
) -> HRESULT {
    if stream.is_null() || command.is_null() {
        return E_INVALIDARG;
    }
    // SAFETY: a stream from `XDspActivate`, the title's command. Shared: our
    // threads may be running the stream's block before this one.
    let (stream, command) = unsafe { (&*stream, &*command) };
    if stream.asynchronous && !command.output.is_null() && !command.input.is_null() {
        let status = stream.status.get();
        // SAFETY: only the title's submitting thread writes `submitted`.
        let next =
            unsafe { std::ptr::read_volatile(&raw const (*status).submitted) }.wrapping_add(1);
        // SAFETY: the status block is read by title code on other threads.
        unsafe { std::ptr::write_volatile(&raw mut (*status).submitted, next) };
        if !ticket.is_null() {
            // SAFETY: optional out parameter.
            unsafe { ticket.write(next) };
        }
        submit_to_our_threads(stream, command, next);
        return S_OK;
    }
    // A block that completes here may follow ones still on our threads
    // (no input or output): those complete first, so tickets stay in order.
    // Blocking wait (no spin on the title's mixer thread); no limit, as
    // before: completing this one early would break the ticket order.
    while !wait_drained(&stream.in_flight, std::time::Duration::from_secs(1)) {}
    let samples = (stream.frames * stream.channels) as usize;
    let mut convolver = stream.convolver.lock().unwrap_or_else(|e| e.into_inner());
    if !command.output.is_null()
        && !command.input.is_null()
        && let Some(convolver) = convolver.as_mut()
    {
        // SAFETY: the title's input and output buffers each hold one block of the stream.
        let (input, output) = unsafe {
            (
                std::slice::from_raw_parts(command.input, samples),
                std::slice::from_raw_parts_mut(command.output, samples),
            )
        };
        convolver.process(input, output, command.gains[0] * gain());
    } else if !command.output.is_null() {
        // SAFETY: the title's output buffer holds one block of the stream.
        unsafe { std::ptr::write_bytes(command.output, 0, samples) };
    }
    drop(convolver);
    let status = stream.status.get();
    // SAFETY: the status block is read by title code on other threads; only
    // this thread writes it now (nothing of the stream is in flight).
    let next = unsafe { std::ptr::read_volatile(&raw const (*status).submitted) }.wrapping_add(1);
    // SAFETY: as above.
    unsafe {
        std::ptr::write_volatile(&raw mut (*status).submitted, next);
        std::ptr::write_volatile(&raw mut (*status).result, S_OK);
        std::ptr::write_volatile(&raw mut (*status).completed, next);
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

    #[test]
    fn convolution_stream_as_the_title_drives_it() {
        let mut base = vec![0u8; 0x10_0000];
        let mut dsp = std::ptr::null_mut();
        assert_eq!(
            XDspConnectWithMaximumStreamLimit(
                base.as_mut_ptr().cast(),
                0x10_0000,
                24,
                0x80,
                1,
                &mut dsp
            ),
            S_OK
        );
        let ir = vec![0f32; 0x800];
        // Stereo convolution with option 2, as the title asks for.
        let desc = StreamDesc {
            kind: CONVOLUTION,
            options: 2,
            frames: 0x400,
            channels: 2,
            ir_floats: 0x800,
            ir: ir.as_ptr(),
        };
        let (mut status, mut stream) = (std::ptr::null(), std::ptr::null_mut());
        assert_eq!(XDspActivate(dsp, &desc, &mut status, &mut stream), S_OK);
        let mut output = vec![1f32; 0x800];
        let input = vec![0.5f32; 0x800];
        let command = Command {
            gains: [1.0, 1.0],
            input: input.as_ptr(),
            output: output.as_mut_ptr(),
            reserved: 0,
        };
        let mut ticket = 0;
        assert_eq!(XDspSubmitCommand(stream, &command, &mut ticket), S_OK);
        // SAFETY: the stream's status block.
        let (completed, result) = unsafe { ((*status).completed, (*status).result) };
        assert_eq!((completed, result), (ticket, S_OK));
        assert!(output.iter().all(|&s| s == 0.0));
        assert_eq!(XDspDeactivate(stream), S_OK);

        // Mono streams refuse stereo options; transforms are mono only.
        let bad = StreamDesc {
            channels: 1,
            ..desc
        };
        assert_eq!(
            XDspActivate(dsp, &bad, &mut status, &mut stream),
            E_INVALIDARG
        );
        let transform = StreamDesc {
            kind: 2,
            options: 0,
            channels: 1,
            ir_floats: 0,
            ir: std::ptr::null(),
            ..desc
        };
        assert_eq!(
            XDspActivate(dsp, &transform, &mut status, &mut stream),
            S_OK
        );
        assert_eq!(XDspDeactivate(stream), S_OK);
        assert_eq!(XDspDisconnect(dsp), S_OK);
    }

    #[test]
    fn a_mono_convolution_is_computed() {
        let mut base = vec![0u8; 0x10_0000];
        let mut dsp = std::ptr::null_mut();
        assert_eq!(
            XDspConnectWithMaximumStreamLimit(
                base.as_mut_ptr().cast(),
                0x10_0000,
                24,
                0x80,
                1,
                &mut dsp
            ),
            S_OK
        );
        // a response of one sample, 0.5, two samples late
        let ir = convolve::layout(&[0.0, 0.0, 0.5]);
        let desc = StreamDesc {
            kind: CONVOLUTION,
            options: 0,
            frames: 0x400,
            channels: 1,
            ir_floats: ir.len() as u32,
            ir: ir.as_ptr(),
        };
        let (mut status, mut stream) = (std::ptr::null(), std::ptr::null_mut());
        assert_eq!(XDspActivate(dsp, &desc, &mut status, &mut stream), S_OK);
        let input: Vec<f32> = (0..0x400).map(|i| (i % 7) as f32 / 7.0).collect();
        let mut output = vec![0f32; 0x400];
        let command = Command {
            gains: [1.0, 1.0],
            input: input.as_ptr(),
            output: output.as_mut_ptr(),
            reserved: 0,
        };
        let mut ticket = 0;
        assert_eq!(XDspSubmitCommand(stream, &command, &mut ticket), S_OK);
        for n in 2..0x400 {
            let want = input[n - 2] * 0.5 * gain();
            assert!(
                (output[n] - want).abs() < 1e-4,
                "sample {n}: {} vs {want}",
                output[n]
            );
        }
        assert_eq!(XDspDeactivate(stream), S_OK);
        assert_eq!(XDspDisconnect(dsp), S_OK);
    }

    /// Blocks convolved on our threads come out bit for bit as at once, in
    /// order, each complete when its ticket is, in place as the title's
    /// submix gives them (after ReVIctory `04d9ff39`'s test).
    #[test]
    fn convolves_on_our_threads_as_at_once() {
        let mut base = vec![0u8; 0x10_0000];
        let mut dsp = std::ptr::null_mut();
        assert_eq!(
            XDspConnectWithMaximumStreamLimit(
                base.as_mut_ptr().cast(),
                0x10_0000,
                24,
                8,
                1,
                &mut dsp
            ),
            S_OK
        );
        let p = 0x400usize;
        // A long decaying response: several partitions.
        let taps: Vec<f32> = (0..8 * p)
            .map(|i| ((i * 37 % 101) as f32 / 101.0 - 0.5) * (-(i as f32) / 2000.0).exp())
            .collect();
        let ir = convolve::layout(&taps);
        let desc = StreamDesc {
            kind: CONVOLUTION,
            options: 0,
            frames: p as u32,
            channels: 1,
            ir_floats: ir.len() as u32,
            ir: ir.as_ptr(),
        };
        let blocks = 40;
        let mut outputs = Vec::new();
        for on_threads in [false, true] {
            let (mut status, mut stream) = (std::ptr::null(), std::ptr::null_mut());
            assert_eq!(XDspActivate(dsp, &desc, &mut status, &mut stream), S_OK);
            // SAFETY: the stream just made, before any command.
            unsafe { (*stream).asynchronous = on_threads };
            // SAFETY: as above.
            let convolved = unsafe { &(*stream).convolver }.lock().unwrap().is_some();
            assert!(convolved, "not convolved");
            let mut all = Vec::new();
            for b in 0..blocks {
                // Ramps, with a silent block now and then.
                let mut block: Vec<f32> = (0..p)
                    .map(|i| {
                        (((i + 13 * b) * 7919 % 211) as f32 / 211.0 - 0.5)
                            * if b % 9 == 4 { 0.0 } else { 1.0 }
                    })
                    .collect();
                let command = Command {
                    gains: [(b % 3) as f32 / 2.0 + 0.25, 1.0],
                    input: block.as_ptr(),
                    output: block.as_mut_ptr(),
                    reserved: 0,
                };
                let mut ticket = 0;
                assert_eq!(XDspSubmitCommand(stream, &command, &mut ticket), S_OK);
                assert_eq!(ticket, b as u32 + 1);
                let since = std::time::Instant::now();
                // SAFETY: the stream's status block.
                while unsafe { std::ptr::read_volatile(&(*status).completed) } != ticket {
                    assert!(since.elapsed().as_secs() < 10, "block {b} never completed");
                    std::thread::yield_now();
                }
                std::sync::atomic::fence(Ordering::Acquire);
                all.extend_from_slice(&block);
            }
            assert_eq!(XDspDeactivate(stream), S_OK);
            assert!(all.iter().any(|v| v.abs() > 1e-3), "silent");
            outputs.push(all);
        }
        assert!(
            outputs[0]
                .iter()
                .map(|v| v.to_bits())
                .eq(outputs[1].iter().map(|v| v.to_bits())),
            "differs on our threads"
        );
        assert_eq!(XDspDisconnect(dsp), S_OK);
    }

    /// A block with no input or output, submitted while earlier blocks still
    /// run on our threads, completes after them: tickets stay in order and
    /// the earlier outputs are those computed at once, bit for bit.
    #[test]
    fn an_empty_block_waits_for_the_ones_on_our_threads() {
        let mut base = vec![0u8; 0x10_0000];
        let mut dsp = std::ptr::null_mut();
        assert_eq!(
            XDspConnectWithMaximumStreamLimit(
                base.as_mut_ptr().cast(),
                0x10_0000,
                24,
                8,
                1,
                &mut dsp
            ),
            S_OK
        );
        let p = 0x400usize;
        let taps: Vec<f32> = (0..4 * p)
            .map(|i| ((i * 31 % 97) as f32 / 97.0 - 0.5) * (-(i as f32) / 1500.0).exp())
            .collect();
        let ir = convolve::layout(&taps);
        let desc = StreamDesc {
            kind: CONVOLUTION,
            options: 0,
            frames: p as u32,
            channels: 1,
            ir_floats: ir.len() as u32,
            ir: ir.as_ptr(),
        };
        let blocks = 6usize;
        let mut outputs = Vec::new();
        for on_threads in [false, true] {
            let (mut status, mut stream) = (std::ptr::null(), std::ptr::null_mut());
            assert_eq!(XDspActivate(dsp, &desc, &mut status, &mut stream), S_OK);
            // SAFETY: the stream just made, before any command.
            unsafe { (*stream).asynchronous = on_threads };
            let mut buffers: Vec<Vec<f32>> = (0..blocks)
                .map(|b| {
                    (0..p)
                        .map(|i| ((i + 17 * b) * 7919 % 223) as f32 / 223.0 - 0.5)
                        .collect()
                })
                .collect();
            // All blocks at once, without waiting for any.
            for (b, block) in buffers.iter_mut().enumerate() {
                let command = Command {
                    gains: [0.75, 1.0],
                    input: block.as_ptr(),
                    output: block.as_mut_ptr(),
                    reserved: 0,
                };
                let mut ticket = 0;
                assert_eq!(XDspSubmitCommand(stream, &command, &mut ticket), S_OK);
                assert_eq!(ticket, b as u32 + 1);
            }
            let empty = Command {
                gains: [1.0, 1.0],
                input: std::ptr::null(),
                output: std::ptr::null_mut(),
                reserved: 0,
            };
            let mut ticket = 0;
            assert_eq!(XDspSubmitCommand(stream, &empty, &mut ticket), S_OK);
            assert_eq!(ticket, blocks as u32 + 1);
            // SAFETY: the stream's status and count; nothing is in flight.
            let (completed, in_flight) = unsafe {
                (
                    std::ptr::read_volatile(&(*status).completed),
                    (*stream).in_flight.load(Ordering::Acquire),
                )
            };
            assert_eq!(in_flight, 0);
            assert_eq!(completed, ticket);
            assert_eq!(XDspDeactivate(stream), S_OK);
            outputs.push(buffers.concat());
        }
        assert!(
            outputs[0]
                .iter()
                .map(|v| v.to_bits())
                .eq(outputs[1].iter().map(|v| v.to_bits())),
            "differs on our threads"
        );
        assert_eq!(XDspDisconnect(dsp), S_OK);
    }
}
