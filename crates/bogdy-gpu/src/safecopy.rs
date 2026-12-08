//! Reads of title memory in place, without a call into the system (x86_64
//! builds), where we know the pages are readable before touching them.
//!
//! A refresh reads title memory through the kernel
//! (`crate::host::copy_mapped`, `ReadProcessMemory` of our own process) so
//! that a page that is not there (the runtime remapping it, a streamed
//! texture's missing mips) makes the read fail instead of faulting. That is
//! a system call per range: 19,592 a frame in the refresh phase of one run,
//! 75.9 ms with their bytes, and under Wine each one also takes the lock
//! over the process's memory map.
//!
//! Here the bytes are copied by one `rep movsb`, only where the source is
//! known readable from our own notes, decided before the copy
//! (`crate::watch::read_only_why`): every 64 KiB block of the range is
//! view memory we made read-only ourselves and the runtime has not remapped
//! since, and the copy runs while the runtime cannot remap it
//! (`crate::watch::title_memory_reading_now`). Only into memory of ours
//! (`crate::host::read_to`). Anything else (write-watched heaps, whose
//! protection is the title's; blocks open for writing; memory that is no
//! title memory, such as the thread stack beside title memory that one run
//! read through its guard page) goes through the kernel, as before.
//!
//! Two kinds of memory are read in place with the guards not asked:
//! - a range that lies whole in one of the title's heaps committed at their
//!   reservation, the write-combined heap and the coherent heaps
//!   (`crate::regions::in_committed_heap`), with nothing asked at all: the
//!   title makes each with one call that reserves and commits it readable
//!   and writable, the runtime answers the call with plain committed memory
//!   and maps no view into it (`bogdy_hle`, `XMemVirtualAlloc`), the
//!   title has no call that changes a protection, and it frees them only as
//!   it ends. Buffer objects' and taken buffers' bytes are read from them
//!   at every close of a lock;
//! - a range that views the runtime mapped show whole
//!   (`crate::titleviews::shown`), asked while the mapping holds still, for
//!   every reader ([`read`] says why such a view is readable).
//!
//! A vectored handler stays as a backstop: an access violation or in-page
//! error at the routine's one copy instruction sends the thread to the
//! failure return, and the kernel then reads the range. The reads above
//! expect none; one reader relies on it ([`copy_known`] of memory that
//! may be gone). Guard pages and stack overflows are not taken.

#[cfg(target_arch = "x86_64")]
std::arch::global_asm!(
    ".section .text,\"xr\"",
    ".p2align 4",
    ".globl bogdy_read_in_place",
    ".def bogdy_read_in_place; .scl 2; .type 32; .endef",
    ".seh_proc bogdy_read_in_place",
    "bogdy_read_in_place:",
    "push rdi",
    ".seh_pushreg rdi",
    "push rsi",
    ".seh_pushreg rsi",
    ".seh_endprologue",
    "mov rdi, rcx",
    "mov rsi, rdx",
    "mov rcx, r8",
    ".globl bogdy_read_in_place_at",
    "bogdy_read_in_place_at:",
    "rep movsb",
    "xor eax, eax",
    "pop rsi",
    "pop rdi",
    "ret",
    ".globl bogdy_read_in_place_fault",
    "bogdy_read_in_place_fault:",
    "mov eax, 1",
    "pop rsi",
    "pop rdi",
    "ret",
    ".seh_endproc",
);

// The small-copy routine (BOGDY_SMALL_COPY_SSE2): the same contract as
// `bogdy_read_in_place`, for short ranges, where `rep movsb` is several times
// slower than vector moves (its start-up cost, on Zen 2: 3.9-6.0 GB/s at 256
// bytes against 15-16 for vector moves, equal from about 4 KiB: the idea and
// the numbers are ReVIctory's 173, from Darner, GPL-3.0; the routine is
// written here). It copies with unaligned loads and stores, the end of the
// range overlapping the last piece (the source and the destination never
// overlap), and uses no stack and no register a caller keeps, so a fault in
// it goes straight to the failure return (`on_fault`).
#[cfg(target_arch = "x86_64")]
std::arch::global_asm!(
    ".section .text,\"xr\"",
    ".p2align 4",
    ".globl bogdy_read_small",
    ".def bogdy_read_small; .scl 2; .type 32; .endef",
    ".seh_proc bogdy_read_small",
    "bogdy_read_small:",
    ".seh_endprologue",
    "cmp r8, 16",
    "jb .Lsmall_below_16",
    "cmp r8, 32",
    "ja .Lsmall_above_32",
    "movdqu xmm0, xmmword ptr [rdx]",
    "movdqu xmm1, xmmword ptr [rdx + r8 - 16]",
    "movdqu xmmword ptr [rcx], xmm0",
    "movdqu xmmword ptr [rcx + r8 - 16], xmm1",
    "xor eax, eax",
    "ret",
    ".Lsmall_above_32:",
    "cmp r8, 64",
    "ja .Lsmall_above_64",
    "movdqu xmm0, xmmword ptr [rdx]",
    "movdqu xmm1, xmmword ptr [rdx + 16]",
    "movdqu xmm2, xmmword ptr [rdx + r8 - 32]",
    "movdqu xmm3, xmmword ptr [rdx + r8 - 16]",
    "movdqu xmmword ptr [rcx], xmm0",
    "movdqu xmmword ptr [rcx + 16], xmm1",
    "movdqu xmmword ptr [rcx + r8 - 32], xmm2",
    "movdqu xmmword ptr [rcx + r8 - 16], xmm3",
    "xor eax, eax",
    "ret",
    ".Lsmall_above_64:",
    "lea r9, [rdx + r8 - 64]",
    "lea r10, [rcx + r8 - 64]",
    ".Lsmall_loop:",
    "movdqu xmm0, xmmword ptr [rdx]",
    "movdqu xmm1, xmmword ptr [rdx + 16]",
    "movdqu xmm2, xmmword ptr [rdx + 32]",
    "movdqu xmm3, xmmword ptr [rdx + 48]",
    "movdqu xmmword ptr [rcx], xmm0",
    "movdqu xmmword ptr [rcx + 16], xmm1",
    "movdqu xmmword ptr [rcx + 32], xmm2",
    "movdqu xmmword ptr [rcx + 48], xmm3",
    "add rdx, 64",
    "add rcx, 64",
    "cmp rdx, r9",
    "jb .Lsmall_loop",
    "movdqu xmm0, xmmword ptr [r9]",
    "movdqu xmm1, xmmword ptr [r9 + 16]",
    "movdqu xmm2, xmmword ptr [r9 + 32]",
    "movdqu xmm3, xmmword ptr [r9 + 48]",
    "movdqu xmmword ptr [r10], xmm0",
    "movdqu xmmword ptr [r10 + 16], xmm1",
    "movdqu xmmword ptr [r10 + 32], xmm2",
    "movdqu xmmword ptr [r10 + 48], xmm3",
    "xor eax, eax",
    "ret",
    ".Lsmall_below_16:",
    "cmp r8, 8",
    "jb .Lsmall_below_8",
    "mov rax, qword ptr [rdx]",
    "mov r9, qword ptr [rdx + r8 - 8]",
    "mov qword ptr [rcx], rax",
    "mov qword ptr [rcx + r8 - 8], r9",
    "xor eax, eax",
    "ret",
    ".Lsmall_below_8:",
    "cmp r8, 4",
    "jb .Lsmall_below_4",
    "mov eax, dword ptr [rdx]",
    "mov r9d, dword ptr [rdx + r8 - 4]",
    "mov dword ptr [rcx], eax",
    "mov dword ptr [rcx + r8 - 4], r9d",
    "xor eax, eax",
    "ret",
    ".Lsmall_below_4:",
    "test r8, r8",
    "jz .Lsmall_done",
    "mov r10, r8",
    "shr r10, 1",
    "movzx eax, byte ptr [rdx]",
    "movzx r11d, byte ptr [rdx + r10]",
    "movzx r9d, byte ptr [rdx + r8 - 1]",
    "mov byte ptr [rcx], al",
    "mov byte ptr [rcx + r10], r11b",
    "mov byte ptr [rcx + r8 - 1], r9b",
    ".Lsmall_done:",
    "xor eax, eax",
    "ret",
    ".globl bogdy_read_small_fault",
    "bogdy_read_small_fault:",
    "mov eax, 1",
    "ret",
    ".seh_endproc",
);

// The long-copy routine (BOGDY_COPY_AVX2): the same contract as
// `bogdy_read_in_place`, for ranges over the small-copy bound, with 32-byte
// AVX2 moves, 128 bytes a loop, the destination aligned to 32 after an
// unaligned head. Into write-combined upload memory `rep movsb` runs well
// under what vector stores reach on AMD (larpcity/larp PR #3568, f2d20c99,
// GPL-3.0: routine ported, names ours). Only volatile registers; a fault
// anywhere from `bogdy_read_avx2_begin` to `bogdy_read_avx2_end` goes to
// `bogdy_read_avx2_fault`.
#[cfg(target_arch = "x86_64")]
std::arch::global_asm!(
    ".section .text,\"xr\"",
    ".p2align 4",
    ".globl bogdy_read_avx2",
    ".def bogdy_read_avx2; .scl 2; .type 32; .endef",
    ".seh_proc bogdy_read_avx2",
    "bogdy_read_avx2:",
    ".seh_endprologue",
    ".globl bogdy_read_avx2_begin",
    "bogdy_read_avx2_begin:",
    "cmp r8, 128",
    "jb 3f",
    "vmovdqu ymm0, ymmword ptr [rdx]",
    "vmovdqu ymmword ptr [rcx], ymm0",
    "mov rax, rcx",
    "and rax, 31",
    "mov r9, 32",
    "sub r9, rax",
    "add rcx, r9",
    "add rdx, r9",
    "sub r8, r9",
    "cmp r8, 128",
    "jb 3f",
    ".p2align 4",
    "2:",
    "vmovdqu ymm0, ymmword ptr [rdx]",
    "vmovdqu ymm1, ymmword ptr [rdx + 32]",
    "vmovdqu ymm2, ymmword ptr [rdx + 64]",
    "vmovdqu ymm3, ymmword ptr [rdx + 96]",
    "vmovdqa ymmword ptr [rcx], ymm0",
    "vmovdqa ymmword ptr [rcx + 32], ymm1",
    "vmovdqa ymmword ptr [rcx + 64], ymm2",
    "vmovdqa ymmword ptr [rcx + 96], ymm3",
    "add rdx, 128",
    "add rcx, 128",
    "sub r8, 128",
    "cmp r8, 128",
    "jae 2b",
    "3:",
    "cmp r8, 32",
    "jb 4f",
    "vmovdqu ymm0, ymmword ptr [rdx]",
    "vmovdqu ymmword ptr [rcx], ymm0",
    "add rdx, 32",
    "add rcx, 32",
    "sub r8, 32",
    "jmp 3b",
    "4:",
    "cmp r8, 8",
    "jb 5f",
    "mov rax, qword ptr [rdx]",
    "mov qword ptr [rcx], rax",
    "add rdx, 8",
    "add rcx, 8",
    "sub r8, 8",
    "jmp 4b",
    "5:",
    "test r8, r8",
    "jz 6f",
    "mov al, byte ptr [rdx]",
    "mov byte ptr [rcx], al",
    "inc rdx",
    "inc rcx",
    "dec r8",
    "jmp 5b",
    ".globl bogdy_read_avx2_end",
    "bogdy_read_avx2_end:",
    "6:",
    "vzeroupper",
    "xor eax, eax",
    "ret",
    ".globl bogdy_read_avx2_fault",
    "bogdy_read_avx2_fault:",
    "vzeroupper",
    "mov eax, 1",
    "ret",
    ".seh_endproc",
);

#[cfg(target_arch = "x86_64")]
unsafe extern "C" {
    /// Copies `len` bytes from `src` to `dst`; 0 if done, 1 if a page
    /// faulted (part of `dst` may be written).
    fn bogdy_read_in_place(dst: *mut u8, src: *const u8, len: usize) -> u32;
    /// [`bogdy_read_in_place`] with AVX2 moves (only where the CPU has AVX2).
    fn bogdy_read_avx2(dst: *mut u8, src: *const u8, len: usize) -> u32;
    static bogdy_read_avx2_begin: u8;
    static bogdy_read_avx2_end: u8;
    static bogdy_read_avx2_fault: u8;
    /// The copy instruction, and where a fault in it goes on.
    static bogdy_read_in_place_at: u8;
    static bogdy_read_in_place_fault: u8;
    /// [`bogdy_read_in_place`] with vector moves, for short ranges; a fault
    /// anywhere from its start to `bogdy_read_small_fault` returns 1.
    fn bogdy_read_small(dst: *mut u8, src: *const u8, len: usize) -> u32;
    static bogdy_read_small_fault: u8;
}

/// The longest range [`copy_in_place`] copies with [`bogdy_read_small`]: 1024
/// bytes, or `BOGDY_SMALL_COPY_BYTES`; `BOGDY_SMALL_COPY_SSE2=0` makes it 0
/// (every range by `rep movsb`, as before). What lands in `dst` is the same
/// either way.
#[cfg(target_arch = "x86_64")]
pub(crate) fn small_copy_max() -> usize {
    static MAX: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    *MAX.get_or_init(|| {
        if std::env::var("BOGDY_SMALL_COPY_SSE2").is_ok_and(|v| matches!(v.trim(), "0" | "off")) {
            return 0;
        }
        std::env::var("BOGDY_SMALL_COPY_BYTES")
            .ok()
            .and_then(|v| v.trim().parse().ok())
            .unwrap_or(1024)
    })
}

/// Copies `len` bytes of source memory to `dst` with the routine for its
/// length: false if a page faulted (the vectored handler sent the copy to
/// its failure return; part of `dst` may be written).
///
/// # Safety
/// `dst` is mapped writable memory of ours of `len` bytes that does not
/// overlap the source; a fault reading the source is the answer.
#[cfg(target_arch = "x86_64")]
unsafe fn copy_in_place(dst: *mut u8, src: *const u8, len: usize) -> bool {
    // SAFETY: the caller's.
    unsafe { copy_with(dst, src, len, small_copy_max(), avx2_copy()) }
}

/// `BOGDY_COPY_AVX2` (V1.5, default on where the CPU has AVX2; `0` = `rep movsb`
/// as before): ranges over the small-copy bound are copied by
/// [`bogdy_read_avx2`]. [larpcity/larp PR #3568, GPL-3.0]
#[cfg(target_arch = "x86_64")]
pub(crate) fn avx2_copy() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        crate::lean::on_off(bogdy_core::switches::var("BOGDY_COPY_AVX2").as_deref(), true)
            && std::is_x86_feature_detected!("avx2")
    })
}

/// [`copy_in_place`] with the longest short range given, and whether longer
/// ones take the AVX2 routine (only where the CPU has AVX2).
///
/// # Safety
/// As [`copy_in_place`].
#[cfg(target_arch = "x86_64")]
unsafe fn copy_with(dst: *mut u8, src: *const u8, len: usize, small_max: usize, avx2: bool) -> bool {
    // SAFETY: the caller's.
    unsafe {
        if len <= small_max {
            bogdy_read_small(dst, src, len) == 0
        } else if avx2 {
            bogdy_read_avx2(dst, src, len) == 0
        } else {
            bogdy_read_in_place(dst, src, len) == 0
        }
    }
}

#[cfg(target_arch = "x86_64")]
fn install() {
    use windows_sys::Win32::Foundation::{EXCEPTION_ACCESS_VIOLATION, EXCEPTION_IN_PAGE_ERROR, NTSTATUS};
    use windows_sys::Win32::System::Diagnostics::Debug::{
        AddVectoredExceptionHandler, EXCEPTION_CONTINUE_EXECUTION, EXCEPTION_CONTINUE_SEARCH, EXCEPTION_POINTERS,
    };
    unsafe extern "system" fn on_fault(info: *mut EXCEPTION_POINTERS) -> i32 {
        // SAFETY: the system passes the exception being dispatched and the
        // faulting thread's context.
        unsafe {
            let r = &*(*info).ExceptionRecord;
            let code = r.ExceptionCode;
            if code != EXCEPTION_ACCESS_VIOLATION as NTSTATUS && code != EXCEPTION_IN_PAGE_ERROR as NTSTATUS {
                return EXCEPTION_CONTINUE_SEARCH;
            }
            let context = &mut *(*info).ContextRecord;
            let rip = context.Rip as usize;
            // Not expected (the source is known readable, the destination
            // is ours): the kernel reads the range, as it would have.
            if rip == std::ptr::addr_of!(bogdy_read_in_place_at) as usize {
                context.Rip = std::ptr::addr_of!(bogdy_read_in_place_fault) as u64;
                return EXCEPTION_CONTINUE_EXECUTION;
            }
            // The same in the short-range routine, wherever in it.
            let small = bogdy_read_small as *const () as usize;
            if (small..std::ptr::addr_of!(bogdy_read_small_fault) as usize).contains(&rip) {
                context.Rip = std::ptr::addr_of!(bogdy_read_small_fault) as u64;
                return EXCEPTION_CONTINUE_EXECUTION;
            }
            // The same in the AVX2 routine's moves.
            let avx2_begin = std::ptr::addr_of!(bogdy_read_avx2_begin) as usize;
            if (avx2_begin..std::ptr::addr_of!(bogdy_read_avx2_end) as usize).contains(&rip) {
                context.Rip = std::ptr::addr_of!(bogdy_read_avx2_fault) as u64;
                return EXCEPTION_CONTINUE_EXECUTION;
            }
            EXCEPTION_CONTINUE_SEARCH
        }
    }
    static ONCE: std::sync::Once = std::sync::Once::new();
    // SAFETY: the handler reads the exception and moves only a thread that
    // faulted on our copy instruction to that routine's failure return.
    ONCE.call_once(|| unsafe {
        AddVectoredExceptionHandler(1, Some(on_fault));
    });
}

/// Since the last frame-rate line, reads of title memory that went through
/// the kernel, by why, as (reads, bytes): 0 into title memory (a title
/// buffer copy), 1 unused, 2 the runtime was changing the
/// range's mapping, 3 the guards' lock was held, 4 view memory the guards
/// know but do not hold read-only now, 5 memory the guards do not keep.
pub(crate) static NOT_IN_PLACE: [[std::sync::atomic::AtomicU64; 2]; 6] =
    [const { [const { std::sync::atomic::AtomicU64::new(0) }; 2] }; 6];

/// Counts a read the kernel does, `why` as in [`NOT_IN_PLACE`].
pub(crate) fn not_in_place(why: usize, len: usize) {
    NOT_IN_PLACE[why][0].fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    NOT_IN_PLACE[why][1].fetch_add(len as u64, std::sync::atomic::Ordering::Relaxed);
}

/// How a copy or fill step's first read of title memory went
/// ([`step`]); the index of a row of [`STEPS`].
pub(crate) mod how {
    /// In place: views the runtime mapped show every byte ([`super::read`]).
    pub(crate) const VIEWS: u8 = 0;
    /// In place by the guards' rule (blocks read-only by our hand).
    pub(crate) const GUARDS: u8 = 1;
    /// Done on the card (`host::copy_late`, `host::fill_late`): no
    /// read on the CPU.
    #[cfg(feature = "diagnostics")]
    pub(crate) const CARD: u8 = 2;
    /// Through the kernel: the destination is title memory (a title buffer
    /// copy on the CPU), which is only written through it.
    pub(crate) const TITLE_DST: u8 = 3;
    /// Through the kernel: views do not show every byte and the guards'
    /// rule says no.
    pub(crate) const NOT_SHOWN: u8 = 4;
    /// Through the kernel: the runtime was changing the range's mapping.
    pub(crate) const CHANGING: u8 = 5;
    /// Through the kernel: the copy in place faulted (expected never).
    pub(crate) const FAULTED: u8 = 6;
    /// In place: the source lies whole in a heap of the title's committed
    /// at its reservation, for the run ([`super::read`]).
    pub(crate) const HEAPS: u8 = 7;
    /// No read of title memory (nothing to copy, or a diagnostics copy
    /// mode).
    pub(crate) const NONE: u8 = 8;
    #[cfg(feature = "diagnostics")]
    pub(crate) const N: usize = 9;
}

/// Outside a step.
const NOT_STEP: u8 = u8::MAX;

thread_local! {
    /// In a copy or fill step: [`how::NONE`] until its first read says how
    /// it went; [`NOT_STEP`] outside one.
    static STEP: std::cell::Cell<u8> = const { std::cell::Cell::new(NOT_STEP) };
}

/// While it lives, reads of title memory on this thread are a copy or
/// fill step's ([`step`]).
pub(crate) struct Step(());

impl Step {
    /// How the step's first read went ([`how`]).
    #[cfg(feature = "diagnostics")]
    pub(crate) fn how(&self) -> u8 {
        STEP.with(|s| s.get())
    }
}

impl Drop for Step {
    fn drop(&mut self) {
        STEP.with(|s| s.set(NOT_STEP));
    }
}

/// Reads of title memory on this thread are a copy or fill step's until
/// what it returns is dropped.
pub(crate) fn step() -> Step {
    STEP.with(|s| s.set(how::NONE));
    Step(())
}

/// Notes how a read went, if it is a step's first.
pub(crate) fn step_read(how: u8) {
    STEP.with(|s| {
        if s.get() == how::NONE {
            s.set(how);
        }
    });
}

/// Diagnostics: copy and fill steps since the last line, by producer
/// (`crate::host::StepFrom`) and [`how`] their first read went, as
/// (steps, bytes).
#[cfg(feature = "diagnostics")]
static STEPS: [[[std::sync::atomic::AtomicU64; 2]; how::N]; crate::host::StepFrom::N] =
    [const { [const { [const { std::sync::atomic::AtomicU64::new(0) }; 2] }; how::N] }; crate::host::StepFrom::N];

/// Diagnostics: counts a step of `from` of `len` bytes that went `how`.
#[cfg(feature = "diagnostics")]
pub(crate) fn count_step(from: crate::host::StepFrom, how: u8, len: usize) {
    use std::sync::atomic::Ordering::Relaxed;
    let row = &STEPS[from as usize][usize::from(how).min(how::N - 1)];
    row[0].fetch_add(1, Relaxed);
    row[1].fetch_add(len as u64, Relaxed);
}

/// Diagnostics: the steps' lines, one per producer that made steps, per
/// frame.
#[cfg(feature = "diagnostics")]
pub(crate) fn steps_line(frames: f64) {
    use std::sync::atomic::Ordering::Relaxed;
    for from in crate::host::StepFrom::ALL {
        let r: Vec<[f64; 2]> = STEPS[from as usize]
            .iter()
            .map(|r| [r[0].swap(0, Relaxed) as f64 / frames, r[1].swap(0, Relaxed) as f64 / 1e6 / frames])
            .collect();
        let (steps, mb) = r.iter().fold((0.0, 0.0), |(n, b), r| (n + r[0], b + r[1]));
        if steps == 0.0 {
            continue;
        }
        let kernel: f64 = [how::TITLE_DST, how::NOT_SHOWN, how::CHANGING, how::FAULTED]
            .iter()
            .map(|&h| r[usize::from(h)][0])
            .sum();
        let f = |h: u8| {
            let r = r[usize::from(h)];
            format!("{:.0} ({:.2} MB)", r[0], r[1])
        };
        tracing::debug!(
            "  copy and fill steps per frame, {}: {steps:.0} steps, {mb:.2} MB; in place by the runtime's views {}, \
             by the guards' rule {}, in a heap committed at its reservation {}; on the card {}; through the kernel {kernel:.0}: the destination title memory {}, \
             views not showing every byte {}, the runtime changing the mapping {}, the copy in place faulted {}; \
             no read {}",
            from.name(),
            f(how::VIEWS),
            f(how::GUARDS),
            f(how::HEAPS),
            f(how::CARD),
            f(how::TITLE_DST),
            f(how::NOT_SHOWN),
            f(how::CHANGING),
            f(how::FAULTED),
            f(how::NONE),
        );
    }
}

/// Copies `len` bytes of title memory at `src` to `dst` with the routine's
/// one instruction and nothing asked first: for a source the caller knows
/// committed (the fed heap's memory, `crate::heapfeed`, shown whole by the
/// runtime's views when its card buffer was made, and reserved for the
/// run), or for one that may be gone, where a failed read is the answer
/// (a piece's system copy in the streaming allocator's arena, read by the
/// rectangle expansion at submission: `crate::draw`). False if a page
/// faulted (the vectored handler's backstop; part of `dst` may be
/// written): the caller then reads through the kernel or gives up. `dst`
/// is mapped writable memory of ours of `len` bytes.
pub(crate) fn copy_known(src: *const u8, dst: *mut u8, len: usize) -> bool {
    #[cfg(target_arch = "x86_64")]
    {
        install();
        // SAFETY: `dst` is the caller's mapped writable memory of `len`
        // bytes; a fault reading the source goes to the failure return.
        unsafe { copy_in_place(dst, src, len) }
    }
    #[cfg(not(target_arch = "x86_64"))]
    {
        let _ = (src, dst, len);
        false
    }
}

/// Copies `len` bytes of title memory at `src` to `dst` in place; false if
/// it did not (the source is not known readable, the runtime is changing
/// the range's mapping, or reads in place are off): the caller then reads
/// through the kernel. `dst` is mapped writable memory of ours of `len`
/// bytes.
///
/// A source that views the runtime mapped show whole is read in place,
/// whoever reads it. The guards' rule
/// ([`crate::watch::read_only_why`]) knows readable only what they made
/// read-only themselves; memory nothing guards would go to the kernel. A
/// view the runtime mapped and told of (`crate::titleviews::title_memory_view`) is
/// committed (`xmem` commits a reserved section's pages before it tells;
/// under Wine the section is committed whole) and read-write, or read-only
/// by the guards' hand; it stays so until the runtime changes the mapping,
/// which it does only under [`crate::watch::title_memory_remapping`] and
/// after taking the view out of the table
/// ([`crate::watch::title_memory_remapped`]). The read holds
/// [`crate::watch::title_memory_reading_now`] across the question and the
/// copy, so a view found there stays mapped until the bytes are read.
///
/// What it assumes, as the guards do: the title changes view memory's
/// mapping and protection only through the runtime. If not, the copy
/// faults, the vectored handler sends it to the failure return, and the
/// kernel reads the range (counted as "the copy faulted").
pub(crate) fn read(src: *const u8, dst: *mut u8, len: usize) -> bool {
    #[cfg(target_arch = "x86_64")]
    {
        install();
        // A heap the title committed at its reservation: no view of the
        // runtime's, so nothing there is remapped or guarded and neither is
        // asked.
        if crate::regions::in_committed_heap(src as usize, len) {
            // SAFETY: `dst` is the caller's mapped writable memory of `len`
            // bytes; the source is committed readable memory of the
            // title's for the run (a fault goes to the failure return).
            let done = crate::vmcalls::timed(
                || unsafe { copy_in_place(dst, src, len) },
                |_| crate::vmcalls::Vm::ReadInPlace,
            );
            step_read(if done { how::HEAPS } else { how::FAULTED });
            return done;
        }
        // While the runtime cannot change what the range shows; if it is
        // changing it now, the kernel reads it (and waits for it there).
        let Some(_held) = crate::watch::title_memory_reading_now(src as usize, len) else {
            not_in_place(2, len);
            step_read(how::CHANGING);
            return false;
        };
        // A source that views the runtime mapped show whole, asked while
        // the mapping holds still: a step's or any other reader's.
        let shown = crate::titleviews::shown(src as usize, len);
        let taken = if shown {
            how::VIEWS
        } else {
            // Known readable, asked while the mapping holds still.
            let why = crate::watch::read_only_why(src as usize, len);
            if why != 0 {
                not_in_place(2 + usize::from(why), len);
                step_read(how::NOT_SHOWN);
                return false;
            }
            how::GUARDS
        };
        // SAFETY: `dst` is the caller's mapped writable memory of `len`
        // bytes; the source's pages are committed and read-only by our
        // hand, or shown by views the runtime mapped committed, and stay
        // committed while `_held` is held.
        let done = crate::vmcalls::timed(
            || unsafe { copy_in_place(dst, src, len) },
            |_| crate::vmcalls::Vm::ReadInPlace,
        );
        step_read(if done { taken } else { how::FAULTED });
        done
    }
    #[cfg(not(target_arch = "x86_64"))]
    {
        let _ = (src, dst, len);
        false
    }
}

#[cfg(all(test, target_arch = "x86_64"))]
mod tests {
    use super::*;

    /// A source of the length's pattern at an offset, and a destination
    /// with a canary around where the copy goes: every length from 0 to
    /// 4096 and every source and destination alignment, by both routines.
    #[test]
    fn should_copy_the_same_bytes_as_rep_movsb_for_all_lengths_and_alignments() {
        install();
        let mut state = 0x9e37_79b9_7f4a_7c15u64;
        let mut next = move || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state as u8
        };
        let source: Vec<u8> = (0..4096 + 64 + 64).map(|_| next()).collect();
        for len in 0..=4096usize {
            for (so, dof) in [(0usize, 0usize), (1, 0), (0, 1), (3, 5), (7, 13), (15, 1), (16, 16), (31, 63), (63, 31)] {
                let src = &source[so..so + len];
                let mut small = vec![0xA5u8; len + 128];
                let mut movsb = vec![0xA5u8; len + 128];
                let mut wide = vec![0xA5u8; len + 128];
                // SAFETY: both buffers hold `len` bytes at the offset; the
                // source is a separate allocation.
                unsafe {
                    assert!(copy_with(small.as_mut_ptr().add(dof), src.as_ptr(), len, usize::MAX, false));
                    assert!(copy_with(movsb.as_mut_ptr().add(dof), src.as_ptr(), len, 0, false));
                    if std::is_x86_feature_detected!("avx2") {
                        assert!(copy_with(wide.as_mut_ptr().add(dof), src.as_ptr(), len, 0, true));
                    }
                }
                assert_eq!(&small[dof..dof + len], src, "len {len} src+{so} dst+{dof}");
                assert_eq!(small, movsb, "len {len} src+{so} dst+{dof}: canaries or bytes differ");
                if std::is_x86_feature_detected!("avx2") {
                    assert_eq!(wide, movsb, "AVX2: len {len} src+{so} dst+{dof}");
                }
            }
        }
    }

    #[test]
    fn should_choose_the_routine_by_length() {
        install();
        let src = [7u8; 2048];
        for (len, max) in [(100usize, 1024usize), (1024, 1024), (1025, 1024), (2048, 0), (0, 0)] {
            let mut dst = vec![0u8; len];
            // SAFETY: `dst` holds `len` bytes; the source is another buffer.
            assert!(unsafe { copy_with(dst.as_mut_ptr(), src.as_ptr(), len, max, false) });
            assert!(dst.iter().all(|&b| b == 7), "len {len} max {max}");
        }
    }

    /// A source that ends at an unreadable page: the copy returns false from
    /// either routine, in every part of the short one (the vectored handler
    /// sends a fault to the failure return), and the process goes on.
    #[test]
    fn should_return_false_when_the_source_runs_into_an_unreadable_page() {
        use windows_sys::Win32::System::Memory::{
            MEM_COMMIT, MEM_RELEASE, MEM_RESERVE, PAGE_NOACCESS, PAGE_READWRITE, VirtualAlloc, VirtualFree, VirtualProtect,
        };
        install();
        const PAGE: usize = 4096;
        // SAFETY: plain calls on memory this test reserves and releases.
        unsafe {
            let base = VirtualAlloc(std::ptr::null(), 2 * PAGE, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE).cast::<u8>();
            assert!(!base.is_null());
            let mut old = 0;
            assert_ne!(VirtualProtect(base.add(PAGE).cast(), PAGE, PAGE_NOACCESS, &mut old), 0);
            for len in [1usize, 3, 4, 7, 8, 15, 16, 17, 32, 33, 64, 65, 100, 1000, 1024, 1025, 2000] {
                for over in [1usize, 2, len.min(PAGE)] {
                    if over > len || len > PAGE {
                        continue;
                    }
                    // `len` bytes of which the last `over` lie on the dead page.
                    let src = base.add(PAGE - (len - over));
                    let mut dst = vec![0u8; len];
                    for max in [0usize, usize::MAX] {
                        assert!(!copy_with(dst.as_mut_ptr(), src, len, max, false), "len {len} over {over} max {max}");
                    }
                    if std::is_x86_feature_detected!("avx2") {
                        assert!(!copy_with(dst.as_mut_ptr(), src, len, 0, true), "AVX2: len {len} over {over}");
                    }
                    // A readable range of the same length still copies.
                    let ok = base.add(PAGE - len);
                    assert!(copy_with(dst.as_mut_ptr(), ok, len, usize::MAX, false));
                    assert!(!std::is_x86_feature_detected!("avx2") || copy_with(dst.as_mut_ptr(), ok, len, 0, true));
                }
            }
            VirtualFree(base.cast(), 0, MEM_RELEASE);
        }
    }
}