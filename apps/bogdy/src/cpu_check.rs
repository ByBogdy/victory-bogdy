//! The processor check at start.
//!
//! The published build targets `x86-64-v3` (AVX, AVX2, BMI1/2, FMA, F16C,
//! LZCNT, MOVBE). On an older processor the first such instruction raises an
//! illegal-instruction fault (0xC000001D) somewhere deep in the program, which
//! reads like a random crash. This check runs first in `main` and tells the
//! player plainly instead.
//!
//! `is_x86_feature_detected!` can't be used here: with the features enabled
//! at compile time it folds to `true`. The check reads CPUID and XCR0 itself.

#[cfg(all(target_arch = "x86_64", target_feature = "avx2"))]
mod imp {
    use core::arch::x86_64::{__cpuid, __cpuid_count};

    /// The features the build needs that the processor lacks (empty: all there).
    #[inline(never)]
    pub fn missing() -> Vec<&'static str> {
        let mut out = Vec::new();
        // SAFETY: CPUID exists on every x86-64 processor.
        let max = unsafe { __cpuid(0) }.eax;
        let l1 = unsafe { __cpuid(1) };
        let l7 = if max >= 7 { unsafe { __cpuid_count(7, 0) } } else { zero_result() };
        let ext_max = unsafe { __cpuid(0x8000_0000) }.eax;
        let e1 = if ext_max >= 0x8000_0001 { unsafe { __cpuid(0x8000_0001) } } else { zero_result() };
        let osxsave = l1.ecx & (1 << 27) != 0;
        // The OS must save the YMM state (XCR0 bits 1 and 2), or AVX faults.
        let ymm_saved = osxsave && {
            let (lo, _hi): (u32, u32);
            // SAFETY: XGETBV with ECX=0 is valid once OSXSAVE is set.
            unsafe {
                core::arch::asm!("xgetbv", in("ecx") 0u32, out("eax") lo, out("edx") _hi,
                    options(nomem, nostack, preserves_flags));
            }
            lo & 0b110 == 0b110
        };
        let checks: [(&str, bool); 9] = [
            ("AVX", l1.ecx & (1 << 28) != 0 && ymm_saved),
            ("AVX2", l7.ebx & (1 << 5) != 0),
            ("BMI1", l7.ebx & (1 << 3) != 0),
            ("BMI2", l7.ebx & (1 << 8) != 0),
            ("FMA", l1.ecx & (1 << 12) != 0),
            ("F16C", l1.ecx & (1 << 29) != 0),
            ("MOVBE", l1.ecx & (1 << 22) != 0),
            ("LZCNT", e1.ecx & (1 << 5) != 0),
            ("POPCNT", l1.ecx & (1 << 23) != 0),
        ];
        for (name, have) in checks {
            if !have {
                out.push(name);
            }
        }
        out
    }

    fn zero_result() -> core::arch::x86_64::CpuidResult {
        core::arch::x86_64::CpuidResult { eax: 0, ebx: 0, ecx: 0, edx: 0 }
    }
}

/// Stops the program with a clear message when the processor can't run this
/// build. Does nothing on a build without AVX2 (`-CpuTarget generic`).
#[inline(never)]
pub fn require() {
    #[cfg(all(target_arch = "x86_64", target_feature = "avx2"))]
    {
        let missing = imp::missing();
        if missing.is_empty() {
            return;
        }
        let text = format!(
            "This build of VIctory Bogdy needs a processor with AVX2, BMI2 and FMA \
             (x86-64-v3: AMD Ryzen / Intel Haswell or newer).\n\n\
             Missing on this processor: {}.\n\n\
             Ask for the 'generic' build (BUILD_AMD.ps1 -CpuTarget generic).",
            missing.join(", ")
        );
        eprintln!("{text}");
        show(&text);
        std::process::exit(3);
    }
}

#[cfg(all(target_arch = "x86_64", target_feature = "avx2"))]
fn show(text: &str) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW};
    let wide = |s: &str| s.encode_utf16().chain(Some(0)).collect::<Vec<u16>>();
    let body = wide(text);
    let title = wide("VIctory Bogdy");
    // SAFETY: both strings are NUL-terminated UTF-16 that live across the call.
    unsafe { MessageBoxW(core::ptr::null_mut(), body.as_ptr(), title.as_ptr(), MB_OK | MB_ICONERROR) };
}

#[cfg(test)]
mod tests {
    #[test]
    fn should_find_nothing_missing_when_running_the_tests() {
        // The machine that builds the published binary runs it too.
        #[cfg(all(target_arch = "x86_64", target_feature = "avx2"))]
        assert!(super::imp::missing().is_empty());
    }
}
