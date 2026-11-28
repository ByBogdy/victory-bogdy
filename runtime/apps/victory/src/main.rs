// SPDX-License-Identifier: GPL-3.0-or-later
// VIctory Bogdy CLI over the attributed portable runtime and PSO recorder.
mod amd_profile;
mod bogdy_stats;
mod census;
#[cfg(windows)]
#[allow(dead_code)]
mod d3d12_runtime;
mod inspect;
mod run;
mod shader;
mod translate;
#[cfg(windows)]
mod warm;

use anyhow::{Result, ensure};
use clap::{Parser, Subcommand, ValueEnum};
use std::path::PathBuf;

#[derive(Parser)]
#[command(
    name = "victory-amd",
    version,
    about = "VIctory Bogdy AMD experimental runtime with shader and recorded-pipeline preparation"
)]
struct Cli {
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
        #[arg(last = true)]
        title_args: Vec<String>,
    },
    FrameStats {
        file: PathBuf,
    },
    Config,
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

fn main() -> Result<()> {
    #[cfg(windows)]
    d3d12_runtime::match_d3d12_core();
    #[cfg(windows)]
    amd_profile::apply();
    victory_core::logging::init("info");
    match Cli::parse().command {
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
            warm::into_library(None)
        }
        Command::Run {
            exe,
            unimplemented,
            strict,
            execute,
            console,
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
                    std::env::set_var("VICTORY_FSR_FRAMEGEN", "0");
                }
                victory_hle::runtime::set_title_args(title_args);
            }
            #[cfg(not(windows))]
            let _ = title_args;
            run::run(&exe, unimplemented, strict, execute, console)
        }
        Command::FrameStats { file } => bogdy_stats::run(&file),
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
    #[test]
    fn preparation_worker_budget_rejects_zero_and_excessive_counts() {
        assert!(valid_jobs(Some(0)).is_err());
        assert!(valid_jobs(Some(65)).is_err());
        assert_eq!(valid_jobs(Some(2)).unwrap(), Some(2));
    }
}
