//! `bogdy`: the command-line front end.
//!
//! Every command reads the user's own files and writes only to stdout or to
//! the user's cache directory (outside the repository).

mod advisor;
mod agility;
mod census;
mod console_ctrl;
mod copyback;
mod cpu_check;
mod heap_events;
mod hooks;
mod host_name;
mod inspect;
mod menu_exports;
mod mips;
mod mods;
#[cfg(windows)]
mod nvprofile;
mod pieces;
mod range_allocator;
mod run;
mod shader;
mod subrender;
mod translate;
mod ziplogs;

use std::path::PathBuf;

use anyhow::Result;
use clap::{Parser, Subcommand, ValueEnum};

#[derive(Parser)]
#[command(
    name = "victory-amd",
    version,
    about = "Run an Xbox Series title natively on Windows"
)]
struct Cli {
    /// Display language (e.g. en, de, fr, es, pl, pt-BR, tr, zh-CN, zh-TW, auto).
    #[arg(long, global = true, value_name = "TAG")]
    lang: Option<String>,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Summarise one PE image: headers, sections, imports, TLS, build id.
    Inspect {
        file: PathBuf,
        /// List every imported function.
        #[arg(long)]
        imports: bool,
        /// List every exported function.
        #[arg(long)]
        exports: bool,
    },
    /// Aggregate the imports of every PE image under the given paths and
    /// show which ones our runtime covers. Defaults to the game directory
    /// (`BOGDY_GAME_DIR`).
    Census {
        paths: Vec<PathBuf>,
        /// Do not count host pass-through as covered.
        #[arg(long)]
        strict: bool,
        /// List every missing `dll!function`, most used first.
        #[arg(long)]
        missing: bool,
    },
    /// List the `dll!export` pairs an import library describes.
    LibExports {
        lib: PathBuf,
        /// List every export, not just per-DLL counts.
        #[arg(long)]
        list: bool,
    },
    /// Find shader containers in files or directories (also inside engine
    /// archives, if uncompressed) and report their layout.
    ShaderInfo {
        paths: Vec<PathBuf>,
        /// Print one line per container found.
        #[arg(long)]
        verbose: bool,
        /// Also list the decoded native instructions (implies --verbose).
        #[arg(long)]
        disasm: bool,
    },
    /// Run every shader found (containers, SGD5 files) through the
    /// translator and report what it cannot handle yet.
    Translate {
        paths: Vec<PathBuf>,
        /// Check emitted DXIL with dxil.dll's validator (`BOGDY_DXIL`,
        /// else the newest Windows SDK's).
        #[arg(long)]
        validate: bool,
        /// Also create a host D3D12 pipeline for each emitted shader.
        #[arg(long)]
        pipelines: bool,
        /// Print one line per program and outcome.
        #[arg(long)]
        list: bool,
        /// Worker threads (default: every logical core).
        #[arg(long)]
        jobs: Option<usize>,
    },
    /// Prepare, map and bind a title executable; with --execute, run it.
    Run {
        exe: PathBuf,
        /// What unimplemented imports do when called.
        #[arg(long, value_enum, default_value_t = Unimplemented::Trap)]
        unimplemented: Unimplemented,
        /// Disable host pass-through (everything must be implemented by us).
        #[arg(long)]
        strict: bool,
        /// Actually start the title. Without it, stop after binding.
        #[arg(long)]
        execute: bool,
        /// The console model the title sees (device type, memory).
        #[arg(long, value_enum, default_value_t = Console::SeriesX)]
        console: Console,
        /// The title's budget for streamed memory (texture levels and
        /// geometry) in MB, in place of the one it sets for the console it
        /// sees: for a card with less memory than that console. Lower
        /// only; the title drops levels to fit.
        #[arg(long, value_name = "MB")]
        stream_budget: Option<u64>,
        /// The budget of the card's memory the layer goes by, in MB, in
        /// place of the system's where it is lower: for a card other
        /// programs share, or to run as a smaller card.
        #[arg(long, value_name = "MB")]
        card_budget: Option<u64>,
        /// Arguments for the title, after `--` (it reads the whole command
        /// line; a title that relaunches itself passes some).
        #[arg(last = true)]
        title_args: Vec<String>,
    },
    /// Without the title: translate every shader and make every pipeline
    /// the list of earlier runs names (`<BOGDY_CACHE_DIR>/pipelines`), filling
    /// the caches the next start reads. Run with the same `BOGDY_` switches
    /// as the game (scripts/PREPARE_AMD.ps1).
    Prepare,
    /// Show the paths the environment gives (`BOGDY_GAME_DIR`,
    /// `BOGDY_CACHE_DIR`, `BOGDY_DATA_DIR`) and check them.
    Config,
    /// Bundle the latest logs and settings into a `.zip` with the Windows
    /// username stripped out for safe bug reports.
    ZipLogs,
    /// Inspect or set NVIDIA's shader heap (driver setting `0x001ABC0F`) to
    /// 1024 or 2048 MiB to prevent `0x887A0005` Device Lost crashes.
    #[cfg(windows)]
    NvProfile {
        /// Set the shader heap to 1024 or 2048 MiB (requires Administrator).
        #[arg(long, value_name = "MB")]
        mb: Option<u32>,
        /// Remove the "VIctory Bogdy (shader heap)" profile (requires Administrator).
        #[arg(long)]
        remove: bool,
        /// Extra executable names to include alongside `bogdy.exe`.
        #[arg(long = "exe", value_name = "EXE")]
        exes: Vec<String>,
    },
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

/// The upstream engine's switch names (`LARP_*`) still work: each one
/// whose `BOGDY_*` twin is not set is copied to it before anything reads
/// the environment.
fn accept_upstream_switch_names() {
    let old: Vec<(String, std::ffi::OsString)> = std::env::vars_os()
        .filter_map(|(k, v)| {
            let k = k.into_string().ok()?;
            let rest = k.strip_prefix("LARP_")?;
            Some((format!("BOGDY_{rest}"), v))
        })
        .collect();
    for (name, value) in old {
        if std::env::var_os(&name).is_none() {
            // SAFETY: called first in `main`, before any thread is started.
            unsafe { std::env::set_var(&name, value) };
        }
    }
}

/// The physical processor cores (`GetLogicalProcessorInformationEx`, one
/// record per core), or `None` where the system does not say.
#[cfg(windows)]
fn physical_cores() -> Option<usize> {
    use windows_sys::Win32::System::SystemInformation::{GetLogicalProcessorInformationEx, RelationProcessorCore};
    let mut size = 0u32;
    // SAFETY: a size query with no buffer.
    unsafe { GetLogicalProcessorInformationEx(RelationProcessorCore, std::ptr::null_mut(), &mut size) };
    if size == 0 {
        return None;
    }
    let mut buffer = vec![0u64; (size as usize).div_ceil(8)];
    // SAFETY: a buffer of `size` bytes, 8-aligned.
    let ok = unsafe { GetLogicalProcessorInformationEx(RelationProcessorCore, buffer.as_mut_ptr().cast(), &mut size) };
    if ok == 0 {
        return None;
    }
    let bytes = buffer.as_ptr().cast::<u8>();
    let (mut at, mut cores) = (0usize, 0usize);
    while at + 8 <= size as usize {
        // SAFETY: inside the written part of the buffer; each record begins
        // with its relationship and its size in bytes (two u32).
        let record = unsafe { bytes.add(at + 4).cast::<u32>().read_unaligned() } as usize;
        if record == 0 {
            break;
        }
        cores += 1;
        at += record;
    }
    (cores > 0).then_some(cores)
}

#[cfg(not(windows))]
fn physical_cores() -> Option<usize> {
    None
}

/// V1.4 FINAL: the 6-core switch set as the default on processors with at
/// most 8 physical cores (`bogdy_core::cpu_defaults`). Returns the line to
/// log once logging is up.
fn apply_cpu_defaults() -> String {
    use bogdy_core::cpu_defaults::{Action, describe, plan};
    let physical = physical_cores();
    let actions = plan(physical, |n| std::env::var(n).ok());
    for action in &actions {
        // SAFETY: called first in `main`, before any thread is started.
        match action {
            Action::Set(name, value) => unsafe { std::env::set_var(name, value) },
            Action::Clear(name) => unsafe { std::env::remove_var(name) },
        }
    }
    describe(physical, &actions)
}

fn main() -> Result<()> {
    // First: an x86-64-v3 build on a processor without AVX2 must say so, not
    // crash with an illegal instruction later on.
    cpu_check::require();
    accept_upstream_switch_names();
    let cpu_defaults = apply_cpu_defaults();
    bogdy_core::logging::init();
    tracing::info!("{cpu_defaults}");
    bogdy_tracy::thread_name("bogdy-main");
    bogdy_tracy::wait_for_profiler();
    let cli = Cli::parse();
    bogdy_core::i18n::initialize(cli.lang.as_deref());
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
        } => {
            // `BOGDY_VIEW_LIMIT=<null slot>`: translate as on a host whose view heap is capped
            // there, with the end of the title's slots that follows from it.
            if let Some(n) = std::env::var("BOGDY_VIEW_LIMIT").ok().and_then(|v| v.parse().ok()) {
                bogdy_hle::translate_as_host(n);
            }
            translate::run(paths, validate, pipelines, list, jobs)
        }
        Command::Run {
            exe,
            unimplemented,
            strict,
            execute,
            console,
            stream_budget,
            card_budget,
            title_args,
        } => {
            if execute {
                // Before anything that can pull a mod in (see `host_name::apply`).
                let host = host_name::apply();
                advisor::check();
                mods::load_all(host);
            }
            run::run(
                &exe,
                unimplemented,
                strict,
                execute,
                console,
                stream_budget,
                card_budget,
                &title_args,
            )
        }
        Command::Prepare => prepare(),
        Command::Config => show_config(),
        Command::ZipLogs => ziplogs::run(),
        #[cfg(windows)]
        Command::NvProfile { mb, remove, exes } => {
            let own = std::env::current_exe()
                .ok()
                .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()));
            let names = nvprofile::exe_names(own.as_deref(), &exes);
            if remove {
                nvprofile::remove()
            } else if let Some(mb) = mb {
                nvprofile::install(mb, &names)
            } else {
                nvprofile::status(&names)
            }
        }
    }
}

/// VIctory Bogdy: `bogdy prepare` (see [`Command::Prepare`]).
fn prepare() -> Result<()> {
    let cfg = bogdy_core::Config::load()?;
    // The same caches and replacements as `run` uses.
    bogdy_hle::modules::d3d12x::use_shader_cache(cfg.cache_subdir("shaders")?);
    bogdy_hle::modules::d3d12x::shader_replace::open().map_err(anyhow::Error::msg)?;
    let done = bogdy_hle::modules::d3d12x::prepare_offline(|made, of| println!("prepare      {made} / {of} made"))
        .map_err(anyhow::Error::msg)?;
    println!(
        "prepared     {} listed, {} pipelines queued in {:.0} s: {} compiled, {} from their blob, {} with their blob \
         on disk already; translations {} made, {} from the cache",
        done.listed,
        done.queued,
        done.seconds,
        done.compiled,
        done.loaded,
        done.passed_over,
        done.translated,
        done.translations_cached
    );
    Ok(())
}

fn show_config() -> Result<()> {
    let cfg = bogdy_core::Config::load()?;
    let game = match &cfg.game_dir {
        Some(p) if p.exists() => format!("{}", p.display()),
        Some(p) => format!("{}  (does not exist)", p.display()),
        None => "(not set)".to_owned(),
    };
    let tag = bogdy_core::i18n::language();
    let lang_name = bogdy_core::i18n::language_name(tag).unwrap_or(tag);
    println!("language    : {tag} ({lang_name})");
    println!("game_dir    : {game}");
    println!("cache_dir   : {}", cfg.cache_dir.display());
    println!("data_dir    : {}", cfg.data_dir.display());
    for p in cfg.game_dir.iter().chain([&cfg.cache_dir, &cfg.data_dir]) {
        if let Err(e) = bogdy_core::ensure_outside_repo(p) {
            println!("POLICY VIOLATION: {e}");
        }
    }
    Ok(())
}

/// Paths given on the command line, or the game directory (`BOGDY_GAME_DIR`).
pub(crate) fn default_paths(paths: Vec<PathBuf>) -> Result<Vec<PathBuf>> {
    if !paths.is_empty() {
        return Ok(paths);
    }
    let game = bogdy_core::Config::load()?.game_dir;
    anyhow::ensure!(game.is_some(), "no paths given and BOGDY_GAME_DIR is not set");
    Ok(game.into_iter().collect())
}
