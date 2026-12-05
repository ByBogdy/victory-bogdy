// SPDX-License-Identifier: GPL-3.0-or-later
// VIctory Bogdy CLI over the attributed portable runtime and PSO recorder.
mod amd_profile;
mod bogdy_stats;
mod census;
#[cfg(windows)]
#[allow(dead_code)]
mod d3d12_runtime;
#[cfg(windows)]
mod discord_presence;
mod inspect;
mod run;
mod shader;
mod translate;
#[cfg(windows)]
mod warm;

use anyhow::{Result, ensure};
use clap::{Parser, Subcommand, ValueEnum};
use std::path::PathBuf;

#[cfg(test)]
mod cpu_check_tests {
    use super::cpu_feature_missing;

    // Leaf 1 ECX: FMA 12, OSXSAVE 27, AVX 28. Leaf 7 EBX: BMI1 3, AVX2 5, BMI2 8.
    const AVX_OS: u32 = (1 << 27) | (1 << 28);
    const FMA: u32 = 1 << 12;
    const ZEN2_EBX: u32 = (1 << 3) | (1 << 5) | (1 << 8);
    const ALL: [bool; 4] = [true; 4];

    #[test]
    fn a_zen_2_processor_has_what_the_build_uses() {
        assert_eq!(cpu_feature_missing(AVX_OS | FMA, ZEN2_EBX, 7, ALL), None);
    }

    #[test]
    fn each_missing_feature_is_named() {
        // A processor before AVX2 (Sandy Bridge, FX): AVX but no AVX2.
        assert_eq!(cpu_feature_missing(AVX_OS, 0, 7, ALL), Some("AVX2"));
        // A Pentium or Celeron: no AVX at all.
        assert_eq!(cpu_feature_missing(0, ZEN2_EBX, 0, ALL), Some("AVX2"));
        // AVX2 in the processor but Windows does not save the registers.
        assert_eq!(
            cpu_feature_missing(AVX_OS | FMA, ZEN2_EBX, 3, ALL),
            Some("AVX2")
        );
        assert_eq!(cpu_feature_missing(AVX_OS, ZEN2_EBX, 7, ALL), Some("FMA"));
        assert_eq!(
            cpu_feature_missing(AVX_OS | FMA, (1 << 5) | (1 << 8), 7, ALL),
            Some("BMI1")
        );
        assert_eq!(
            cpu_feature_missing(AVX_OS | FMA, (1 << 3) | (1 << 5), 7, ALL),
            Some("BMI2")
        );
    }

    #[test]
    fn a_generic_build_is_never_refused() {
        assert_eq!(cpu_feature_missing(0, 0, 0, [false; 4]), None);
    }
}

#[cfg(all(test, windows))]
mod discord_presence_cli_tests {
    use super::*;

    #[test]
    fn discord_presence_opt_out_is_explicit_and_run_only() {
        for (extra, disabled) in [(None, false), (Some("--no-discord-presence"), true)] {
            let mut args = vec!["victory-amd", "run", "synthetic.exe"];
            args.extend(extra);
            let parsed = Cli::try_parse_from(args).unwrap();
            assert!(
                matches!(parsed.command, Command::Run { no_discord_presence, .. } if no_discord_presence == disabled)
            );
        }
        assert!(
            Cli::try_parse_from([
                "victory-amd",
                "inspect",
                "synthetic.exe",
                "--no-discord-presence"
            ])
            .is_err()
        );
    }
}

#[derive(Parser)]
#[command(
    name = "victory-amd",
    version,
    about = "VIctory Bogdy AMD experimental runtime with shader and recorded-pipeline preparation"
)]
struct Cli {
    #[arg(long, global = true, value_enum, default_value_t = PerformanceProfile::Baseline)]
    performance_profile: PerformanceProfile,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    Inspect {
        file: PathBuf,
        #[arg(long)]
        imports: bool,
        #[arg(long)]
        exports: bool,
    },
    Census {
        paths: Vec<PathBuf>,
        #[arg(long)]
        strict: bool,
        #[arg(long)]
        missing: bool,
    },
    LibExports {
        lib: PathBuf,
        #[arg(long)]
        list: bool,
    },
    ShaderInfo {
        paths: Vec<PathBuf>,
        #[arg(long)]
        verbose: bool,
        #[arg(long)]
        disasm: bool,
    },
    Translate {
        paths: Vec<PathBuf>,
        #[arg(long)]
        validate: bool,
        #[arg(long)]
        pipelines: bool,
        #[arg(long)]
        list: bool,
        #[arg(long)]
        jobs: Option<usize>,
    },
    /// Translate discoverable shaders into the persistent cache.
    Shaders {
        paths: Vec<PathBuf>,
        #[arg(long)]
        jobs: Option<usize>,
    },
    /// Prepare shaders selected by a previously collected shader-hash list.
    WarmShaders {
        file: PathBuf,
        paths: Vec<PathBuf>,
        #[arg(long)]
        jobs: Option<usize>,
    },
    /// Rebuild full recorded PSOs in bounded child processes, resuming valid work.
    #[cfg(windows)]
    Warm {
        #[arg(long)]
        jobs: Option<usize>,
        #[arg(long)]
        limit: Option<usize>,
        #[arg(long)]
        again: bool,
        #[arg(long)]
        used: bool,
        #[arg(long, hide = true)]
        these: Option<String>,
    },
    /// Prepare shaders and previously recorded PSOs. No unknown graphics PSO is fabricated.
    #[cfg(windows)]
    Preload {
        paths: Vec<PathBuf>,
        #[arg(long, default_value_t = 4)]
        shader_jobs: usize,
        #[arg(long, default_value_t = 2)]
        pipeline_jobs: usize,
    },
    /// Whether `preload` ended well for this build, driver and set of switches
    /// (ray tracing or not): exit code 0 if so, 3 if a preparation is needed.
    #[cfg(windows)]
    Prepared,
    /// Bind the local title, or execute with --execute. Defaults to the existing Series X baseline.
    Run {
        exe: PathBuf,
        #[arg(long, value_enum, default_value_t=Unimplemented::Trap)]
        unimplemented: Unimplemented,
        #[arg(long)]
        strict: bool,
        #[arg(long)]
        execute: bool,
        #[arg(long, value_enum, default_value_t=Console::SeriesX)]
        console: Console,
        /// Use the signed AMD PC upscaler and request two-frame interpolation.
        #[arg(long, requires = "fidelityfx_dir")]
        fsr_framegen: bool,
        /// Use the AMD PC upscaler without interpolation for comparison.
        #[arg(long, requires = "fidelityfx_dir")]
        fsr_upscale: bool,
        #[arg(long)]
        fidelityfx_dir: Option<PathBuf>,
        #[arg(long, value_enum, default_value_t = FsrQuality::Quality)]
        fsr_quality: FsrQuality,
        /// Keep the generation swapchain ready but start with generation off (F1 enables it).
        #[arg(long, requires = "fsr_framegen")]
        framegen_start_off: bool,
        /// Explicitly match the texture budget across comparison runs.
        #[arg(long, value_parser = clap::value_parser!(u32).range(50..=97))]
        texture_room_percent: Option<u32>,
        /// Override the existing reserve for render targets; omitted keeps the profile's setting.
        #[arg(long, value_parser = clap::value_parser!(u32).range(0..=8192))]
        texture_target_reserve_mb: Option<u32>,
        /// Experimental CPU recording/submission path; profile preserves the tested setting.
        #[arg(long, value_enum, default_value_t = RecordingMode::Profile)]
        recording_mode: RecordingMode,
        /// Request DXGI immediate presentation if supported, with refusal fallback.
        #[arg(long)]
        allow_tearing: bool,
        /// Disable optional local Discord Rich Presence for this title session.
        #[arg(long)]
        no_discord_presence: bool,
        #[arg(last = true)]
        title_args: Vec<String>,
    },
    FrameStats {
        file: PathBuf,
    },
    Config,
    /// Probe signed AMD libraries and a PC upscale context without title execution.
    #[cfg(windows)]
    FsrCheck {
        #[arg(long)]
        fidelityfx_dir: PathBuf,
    },
}

#[derive(Clone, Copy, ValueEnum)]
enum PerformanceProfile {
    Baseline,
    Portable,
}

#[derive(Clone, Copy, ValueEnum)]
enum RecordingMode {
    Profile,
    Direct,
}
impl RecordingMode {
    fn settings(self) -> &'static [(&'static str, &'static str)] {
        match self {
            Self::Profile => &[],
            Self::Direct => &[
                ("VICTORY_THIN", "0"),
                ("VICTORY_ASYNC_SUBMIT", "1"),
                ("VICTORY_JOIN_PARTS", "0"),
            ],
        }
    }
}
#[derive(Clone, Copy, ValueEnum)]
enum FsrQuality {
    Quality,
    Balanced,
    Performance,
    /// `ultra-quality`: the scene at 3/4 of the output (1.33x), a custom
    /// ratio FSR takes: with the Series X 1440p output (VICTORY_RENDER_1080P=1
    /// or VICTORY_NATIVE_1440P=1), a 1920x1080 scene upscaled to 2560x1440.
    UltraQuality,
    /// `native`: FSR native AA, the scene at the output's size (1.0x); on
    /// the Series S 1920x1080 output a 1920x1080 scene instead of 1280x720.
    Native,
}
impl FsrQuality {
    /// The `VICTORY_DLSS_MODE` name (`victory_hle::streamline::Mode`).
    fn name(self) -> &'static str {
        match self {
            Self::Quality => "quality",
            Self::Balanced => "balanced",
            Self::Performance => "performance",
            Self::UltraQuality => "ultraquality",
            Self::Native => "dlaa",
        }
    }
}

/// `VICTORY_FSR_QUALITY=native|ultraquality|quality|balanced|performance`
/// (unset: `--fsr-quality`'s, as before): the scene's scale of the output
/// for the FSR path, over the launcher's argument, so that an experiment
/// set can raise it (native 1.0 = 1920x1080 on Series S, ultra quality
/// 0.75 = 1440x810, quality 2/3 = 1280x720). The name for
/// `VICTORY_DLSS_MODE`, or `None` for an unset or unknown value.
#[cfg(windows)]
fn fsr_quality_override(text: Option<&str>) -> Option<&'static str> {
    let mode = victory_hle::streamline::Mode::from_name(text?)?;
    Some(mode.name())
}

/// The FSR mode name kept for the Series S profile (`series_s`): one whose
/// scene is larger than 2/3 of the output becomes `quality`. Three forks
/// found the title fixes the Series S scene at 2/3 and stops at its
/// out-of-memory `int3` (+0x2219650) with a larger one (its pool 2 is
/// 1,277 MB on S against 2,199 MB on X): Marvisak/VIctory issue #3901,
/// KyleS98/VIctory-Neo 2b5601af (3 of 3 starts with native/DLAA),
/// eikkapine/victory-amd 17460c98. Smaller scales are kept.
#[cfg(windows)]
fn series_s_scale(name: &'static str, series_s: bool) -> &'static str {
    let larger = victory_hle::streamline::Mode::from_name(name)
        .is_some_and(|m| m.scale() > 2.0 / 3.0 + 1e-4);
    if series_s && larger { "quality" } else { name }
}

#[derive(Clone, Copy, ValueEnum)]
enum Unimplemented {
    Trap,
    Zero,
}
#[derive(Clone, Copy, ValueEnum)]
enum Console {
    SeriesX,
    SeriesS,
}

fn valid_jobs(jobs: Option<usize>) -> Result<Option<usize>> {
    if let Some(n) = jobs {
        ensure!(
            (1..=64).contains(&n),
            "worker count must be between 1 and 64"
        );
    }
    Ok(jobs)
}

/// Of the processor features this build was compiled to use freely (`-C target-cpu=znver2`:
/// AVX2, BMI1, BMI2, FMA), the first this processor or Windows does not offer, from the CPUID
/// words given (leaf 1 ECX, leaf 7 EBX) and XCR0. `needs` says which the build uses: a generic
/// build uses none and is never refused here (a run still needs AVX2 for the title's own code,
/// `run::check_cpu_features`).
///
/// `is_x86_feature_detected!` cannot tell: for a feature the build is compiled with it is `true`
/// without asking the processor.
#[cfg(any(all(windows, target_arch = "x86_64"), test))]
fn cpu_feature_missing(
    leaf1_ecx: u32,
    leaf7_ebx: u32,
    xcr0: u64,
    needs: [bool; 4],
) -> Option<&'static str> {
    let [avx2, bmi1, bmi2, fma] = needs;
    // AVX registers: the processor has them (AVX, OSXSAVE) and Windows saves them (XCR0 bits 1, 2).
    let avx = leaf1_ecx & (1 << 28) != 0 && leaf1_ecx & (1 << 27) != 0 && xcr0 & 6 == 6;
    if avx2 && !(avx && leaf7_ebx & (1 << 5) != 0) {
        Some("AVX2")
    } else if fma && !(avx && leaf1_ecx & (1 << 12) != 0) {
        Some("FMA")
    } else if bmi1 && leaf7_ebx & (1 << 3) == 0 {
        Some("BMI1")
    } else if bmi2 && leaf7_ebx & (1 << 8) == 0 {
        Some("BMI2")
    } else {
        None
    }
}

/// The very first thing a start does: a build for Zen 2 on a processor without AVX2, BMI or FMA
/// ends at its first such instruction (0xC000001D) with nothing said, which players see as "a
/// window opens and closes". Said here instead, and the process ends with that same code so the
/// launcher names the reason too. `VICTORY_SKIP_CPU_CHECK=1` goes on. Kept to plain integer
/// code and out of line: it must itself run on such a processor.
#[cfg(all(windows, target_arch = "x86_64"))]
#[inline(never)]
fn check_build_cpu() {
    let needs = [
        cfg!(target_feature = "avx2"),
        cfg!(target_feature = "bmi1"),
        cfg!(target_feature = "bmi2"),
        cfg!(target_feature = "fma"),
    ];
    if !needs.contains(&true) {
        return;
    }
    use std::arch::x86_64::{__cpuid, __cpuid_count, _xgetbv};
    // SAFETY: CPUID is there on every x86-64 processor; XGETBV only where leaf 1 says so.
    #[allow(unused_unsafe)]
    let (leaf1_ecx, leaf7_ebx, xcr0) = unsafe {
        let leaf1 = __cpuid(1);
        let leaf7 = if __cpuid(0).eax >= 7 {
            __cpuid_count(7, 0).ebx
        } else {
            0
        };
        let xcr0 = if leaf1.ecx & (1 << 27) != 0 {
            _xgetbv(0)
        } else {
            0
        };
        (leaf1.ecx, leaf7, xcr0)
    };
    let Some(missing) = cpu_feature_missing(leaf1_ecx, leaf7_ebx, xcr0, needs) else {
        return;
    };
    if std::env::var_os("VICTORY_SKIP_CPU_CHECK").is_some_and(|v| v == "1") {
        return;
    }
    eprintln!(
        "Error: this processor does not have {missing}, which this build of VIctory Bogdy AMD (made for AMD Zen 2 and newer) uses.          Use the generic build (the windows-x64-generic ZIP; in the launcher choose the generic processor build).          A processor without AVX2 cannot run the title at all. VICTORY_SKIP_CPU_CHECK=1 starts anyway."
    );
    const STATUS_ILLEGAL_INSTRUCTION: u32 = 0xC000_001D;
    std::process::exit(STATUS_ILLEGAL_INSTRUCTION as i32);
}

fn main() -> Result<()> {
    #[cfg(all(windows, target_arch = "x86_64"))]
    check_build_cpu();
    let cli = Cli::parse();
    #[cfg(windows)]
    d3d12_runtime::match_d3d12_core();
    #[cfg(windows)]
    amd_profile::apply(matches!(
        cli.performance_profile,
        PerformanceProfile::Portable
    ));
    victory_core::logging::init("info");
    match cli.command {
        Command::Inspect {
            file,
            imports,
            exports,
        } => inspect::run(&file, imports, exports),
        Command::Census {
            paths,
            strict,
            missing,
        } => census::run(paths, strict, missing),
        Command::LibExports { lib, list } => inspect::lib_exports(&lib, list),
        Command::ShaderInfo {
            paths,
            verbose,
            disasm,
        } => shader::run(paths, verbose || disasm, disasm),
        Command::Translate {
            paths,
            validate,
            pipelines,
            list,
            jobs,
        } => translate::run(paths, validate, pipelines, list, valid_jobs(jobs)?),
        Command::Shaders { paths, jobs } => translate::precompile(paths, valid_jobs(jobs)?),
        Command::WarmShaders { file, paths, jobs } => {
            translate::warm(paths, &file, valid_jobs(jobs)?)
        }
        #[cfg(windows)]
        Command::Warm {
            jobs,
            limit,
            again,
            used,
            these,
        } => warm::run(valid_jobs(jobs)?, limit, again, used, these),
        #[cfg(windows)]
        Command::Preload {
            paths,
            shader_jobs,
            pipeline_jobs,
        } => {
            valid_jobs(Some(shader_jobs))?;
            valid_jobs(Some(pipeline_jobs))?;
            println!(
                "Preparing discoverable shaders, then recorded full PSOs. A first run may have no recorded PSOs yet."
            );
            translate::precompile(paths, Some(shader_jobs))?;
            warm::run(Some(pipeline_jobs), None, false, false, None)?;
            warm::into_library(None)?;
            // (Beta16 team C: what was prepared, for `prepared` and the runs.)
            warm::mark_prepared()
        }
        #[cfg(windows)]
        Command::Prepared => warm::prepared(),
        Command::Run {
            exe,
            unimplemented,
            strict,
            execute,
            console,
            fsr_framegen,
            fsr_upscale,
            fidelityfx_dir,
            fsr_quality,
            framegen_start_off,
            texture_room_percent,
            texture_target_reserve_mb,
            recording_mode,
            allow_tearing,
            no_discord_presence,
            title_args,
        } => {
            #[cfg(windows)]
            {
                // Windows environment is set before this process creates GPU/runtime threads.
                // Only owned process state changes; no global or driver settings are written.
                unsafe {
                    std::env::set_var("VICTORY_PIPELINE_BOOK", "1");
                    std::env::set_var("VICTORY_DLSS", "0");
                    std::env::set_var("VICTORY_FRAMEGEN", "0");
                    std::env::set_var("VICTORY_FSR_FRAMEGEN", if fsr_framegen { "1" } else { "0" });
                    std::env::set_var("VICTORY_TEARING", if allow_tearing { "1" } else { "0" });
                    for (key, value) in recording_mode.settings() {
                        std::env::set_var(key, value);
                    }
                    if fsr_framegen || fsr_upscale {
                        let dir = fidelityfx_dir
                            .as_ref()
                            .ok_or_else(|| anyhow::anyhow!("AMD FSR requires --fidelityfx-dir"))?;
                        std::env::set_var("VICTORY_FIDELITYFX_DIR", dir);
                        std::env::set_var("VICTORY_PC_FSR", "1");
                        std::env::set_var("VICTORY_FSR_PATH", "1");
                        let asked = std::env::var("VICTORY_FSR_QUALITY").ok();
                        let mode = fsr_quality_override(asked.as_deref());
                        if let Some(text) = asked.as_deref().filter(|_| mode.is_none()) {
                            eprintln!(
                                "VICTORY_FSR_QUALITY={text} is not one of native, ultraquality, quality, balanced, performance: --fsr-quality is kept"
                            );
                        }
                        let any_scale =
                            std::env::var("VICTORY_FSR_ANY_SCALE").as_deref() == Ok("1");
                        let chosen = mode.unwrap_or(fsr_quality.name());
                        let kept = series_s_scale(
                            chosen,
                            matches!(console, Console::SeriesS) && !any_scale,
                        );
                        if kept != chosen {
                            eprintln!(
                                "FSR {chosen} is not taken on the Series S profile: the title fixes its scene at 2/3 there (1280x720 for 1920x1080) and a larger one stops it at its out-of-memory handler; {kept} is used. For a sharper scene use the Series X profile (VICTORY_FSR_ANY_SCALE=1 forces it)"
                            );
                        }
                        std::env::set_var("VICTORY_DLSS_MODE", kept);
                        std::env::set_var(
                            "VICTORY_FRAMEGEN_X",
                            if fsr_framegen && !framegen_start_off {
                                "2"
                            } else {
                                "0"
                            },
                        );
                        std::env::set_var(
                            "VICTORY_TEXTURE_ROOM_PERCENT",
                            if fsr_framegen { "80" } else { "90" },
                        );
                    }
                    if let Some(percent) = texture_room_percent {
                        std::env::set_var("VICTORY_TEXTURE_ROOM_PERCENT", percent.to_string());
                    }
                    if let Some(reserve) = texture_target_reserve_mb {
                        std::env::set_var("VICTORY_CARD_ROOM_FOR_TARGETS_MB", reserve.to_string());
                        eprintln!("texture render-target reserve override: {reserve} MiB");
                    }
                }
                // A card with 8 GB of its own or less gets the switches that give its
                // memory back (VICTORY_SMALL_CARD=0: not); other cards are left as they are.
                victory_hle::small_card::apply();
                victory_hle::runtime::set_title_args(title_args);
            }
            #[cfg(not(windows))]
            let _ = (
                title_args,
                framegen_start_off,
                texture_room_percent,
                texture_target_reserve_mb,
                recording_mode,
                allow_tearing,
            );
            run::run(
                &exe,
                unimplemented,
                strict,
                execute,
                console,
                no_discord_presence,
            )
        }
        Command::FrameStats { file } => bogdy_stats::run(&file),
        #[cfg(windows)]
        Command::FsrCheck { fidelityfx_dir } => {
            victory_hle::streamline::use_pc_fsr(&fidelityfx_dir).map_err(anyhow::Error::msg)?;
            let mut asked =
                victory_hle::streamline::Asked::from_env().map_err(anyhow::Error::msg)?;
            asked.fsr_framegen = true;
            asked.fidelityfx_dir = fidelityfx_dir;
            let available = victory_hle::streamline::init(&asked);
            ensure!(
                available.fsr_framegen,
                "AMD frame-generation libraries did not initialize; check the signed SDK directory"
            );
            println!(
                "AMD_PC_UPSCALER_CONTEXT_OK; FSR_FRAMEGEN_LIBRARIES_READY; no title or generated frames tested"
            );
            Ok(())
        }
        Command::Config => {
            let cfg = victory_core::Config::load()?;
            println!("{cfg:#?}");
            Ok(())
        }
    }
}

pub(crate) fn default_paths(paths: Vec<PathBuf>) -> Result<Vec<PathBuf>> {
    if !paths.is_empty() {
        return Ok(paths);
    }
    let cfg = victory_core::Config::load()?;
    let paths: Vec<_> = cfg.game_dir.into_iter().chain(cfg.test_titles).collect();
    ensure!(
        !paths.is_empty(),
        "supply authorized input paths or configure VICTORY_GAME_DIR"
    );
    Ok(paths)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(windows)]
    #[test]
    fn fsr_quality_override_takes_known_names_only() {
        assert_eq!(fsr_quality_override(Some("native")), Some("dlaa"));
        assert_eq!(
            fsr_quality_override(Some(" Ultra-Quality ")),
            Some("ultraquality")
        );
        assert_eq!(fsr_quality_override(Some("quality")), Some("quality"));
        assert_eq!(fsr_quality_override(Some("x")), None);
        assert_eq!(fsr_quality_override(None), None);
        assert_eq!(FsrQuality::Native.name(), "dlaa");
        let cli = Cli::try_parse_from([
            "victory-amd",
            "run",
            "synthetic.exe",
            "--fsr-upscale",
            "--fidelityfx-dir",
            "sdk",
            "--fsr-quality",
            "native",
        ]);
        assert!(cli.is_ok());
    }
    #[test]
    fn amd_fsr_cli_requires_an_explicit_sdk_directory() {
        assert!(
            Cli::try_parse_from(["victory-amd", "run", "synthetic.exe", "--fsr-framegen"]).is_err()
        );
        let cli = Cli::try_parse_from([
            "victory-amd",
            "--performance-profile",
            "portable",
            "run",
            "synthetic.exe",
            "--fsr-framegen",
            "--fidelityfx-dir",
            "sdk",
            "--fsr-quality",
            "balanced",
        ])
        .unwrap();
        assert!(matches!(
            cli.performance_profile,
            PerformanceProfile::Portable
        ));
        assert!(matches!(
            cli.command,
            Command::Run {
                fsr_framegen: true,
                fsr_quality: FsrQuality::Balanced,
                ..
            }
        ));
    }
    /// `--fsr-quality ultra-quality` (the 1080p scene for the 1440p output)
    /// names a mode the runtime knows, at 3/4 of the output.
    #[test]
    fn amd_fsr_cli_takes_the_ultra_quality_ratio() {
        let cli = Cli::try_parse_from([
            "victory-amd",
            "run",
            "synthetic.exe",
            "--console",
            "series-x",
            "--fsr-framegen",
            "--fidelityfx-dir",
            "sdk",
            "--fsr-quality",
            "ultra-quality",
        ])
        .unwrap();
        let Command::Run { fsr_quality, .. } = cli.command else {
            panic!("not a run");
        };
        let mode = victory_hle::streamline::Mode::from_name(fsr_quality.name()).unwrap();
        assert_eq!(mode.render_size([2560, 1440]), [1920, 1080]);
        for q in [
            FsrQuality::Quality,
            FsrQuality::Balanced,
            FsrQuality::Performance,
        ] {
            assert!(victory_hle::streamline::Mode::from_name(q.name()).is_some());
        }
    }

    #[test]
    fn amd_fsr_cli_keeps_the_default_baseline_and_interpolation_off() {
        let cli = Cli::try_parse_from(["victory-amd", "run", "synthetic.exe"]).unwrap();
        assert!(matches!(
            cli.performance_profile,
            PerformanceProfile::Baseline
        ));
        assert!(matches!(
            cli.command,
            Command::Run {
                fsr_framegen: false,
                fsr_upscale: false,
                texture_target_reserve_mb: None,
                ..
            }
        ));
    }
    #[test]
    fn amd_fsr_cli_comparison_controls_require_valid_combinations() {
        assert!(
            Cli::try_parse_from([
                "victory-amd",
                "run",
                "synthetic.exe",
                "--framegen-start-off"
            ])
            .is_err()
        );
        for percent in ["0", "49", "98", "101"] {
            assert!(
                Cli::try_parse_from([
                    "victory-amd",
                    "run",
                    "synthetic.exe",
                    "--texture-room-percent",
                    percent
                ])
                .is_err()
            );
        }
        let cli = Cli::try_parse_from([
            "victory-amd",
            "run",
            "synthetic.exe",
            "--fsr-framegen",
            "--fidelityfx-dir",
            "sdk",
            "--framegen-start-off",
            "--texture-room-percent",
            "80",
            "--recording-mode",
            "direct",
            "--allow-tearing",
        ])
        .unwrap();
        assert!(matches!(
            cli.command,
            Command::Run {
                framegen_start_off: true,
                texture_room_percent: Some(80),
                recording_mode: RecordingMode::Direct,
                allow_tearing: true,
                ..
            }
        ));
        assert!(RecordingMode::Profile.settings().is_empty());
        assert_eq!(
            RecordingMode::Direct.settings(),
            &[
                ("VICTORY_THIN", "0"),
                ("VICTORY_ASYNC_SUBMIT", "1"),
                ("VICTORY_JOIN_PARTS", "0")
            ]
        );
    }
    #[test]
    fn amd_fsr_cli_target_reserve_is_explicit_and_bounded() {
        for (text, expected) in [("0", 0), ("2048", 2048), ("8192", 8192)] {
            let cli = Cli::try_parse_from([
                "victory-amd",
                "run",
                "synthetic.exe",
                "--texture-target-reserve-mb",
                text,
            ])
            .unwrap();
            assert!(matches!(cli.command, Command::Run {
                texture_target_reserve_mb: Some(actual), ..
            } if actual == expected));
        }
        for text in ["-1", "8193", "4294967296", "invalid"] {
            assert!(
                Cli::try_parse_from([
                    "victory-amd",
                    "run",
                    "synthetic.exe",
                    "--texture-target-reserve-mb",
                    text,
                ])
                .is_err()
            );
        }
    }
    #[test]
    fn preparation_worker_budget_rejects_zero_and_excessive_counts() {
        assert!(valid_jobs(Some(0)).is_err());
        assert!(valid_jobs(Some(65)).is_err());
        assert_eq!(valid_jobs(Some(2)).unwrap(), Some(2));
    }
}
