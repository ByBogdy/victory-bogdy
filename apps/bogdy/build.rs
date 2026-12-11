//! Exports the two data symbols the D3D12 loader reads to pick the Agility
//! SDK's runtime (`src/agility.rs`), and compiles the replacement shaders.
//!
//! The replacement shaders (`shaders/replace/`, its `README.md`) are loaded
//! by the layer from `target/shader-replace/`, compiled. They are compiled
//! here so that no build of the program leaves them out or behind their
//! sources: each `<16 hex>.<stage>.hlsl` into `<16 hex>.<stage>.dxil` when
//! that is missing or older than the source or than any include (`*.hlsli`,
//! `*.h` under `shaders/`); and a `.views` or `.interface` file beside a
//! source is copied beside the output. A file that fails, or is misnamed,
//! fails the build.
//!
//! The compiler is dxc: the one `DXC` names, else on a Windows host the
//! newest of the Windows Kits, else `dxc` on the path. Flags: `-O3` (dxc's
//! default, stated); validation on, which also writes the container's hash
//! (native D3D12 refuses a container without one outside developer mode);
//! `-Qstrip_reflect` drops the reflection part, which no runtime reads.
//!
//! The script runs again when anything under `shaders/` changes, and when
//! the output folder does: a compiled file taken out of it (to see a fault
//! go with a replacement) is put back by the next build. A build that
//! wrote into that folder is therefore followed by one more run of the
//! script, which writes nothing.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::SystemTime;

#[allow(dead_code)]
#[path = "../../crates/bogdy-gpu/src/branding.rs"]
mod branding;
// VIctory Bogdy V2.0: the NVIDIA build of the ray-tracing replacements.
mod opaque_rays;

fn icon_resource() {
    use std::path::PathBuf;
    println!("cargo:rerun-if-changed=../../crates/bogdy-gpu/src/branding.rs");
    let out = PathBuf::from(std::env::var_os("OUT_DIR").expect("Cargo OUT_DIR"));
    let icon = out.join("bogdy-vi.ico");
    std::fs::write(&icon, branding::icon_file()).expect("write original project icon");
    let script = out.join("bogdy-icon.rc");
    std::fs::write(
        &script,
        format!(
            "1 ICON \"{}\"\n",
            icon.display().to_string().replace('\\', "/")
        ),
    )
    .expect("write icon resource script");
    let resource = out.join("bogdy-icon.res");
    let rc = resource_compiler().expect("Windows SDK rc.exe is required for the application icon");
    let result = std::process::Command::new(rc)
        .arg("/nologo")
        .arg("/fo")
        .arg(&resource)
        .arg(&script)
        .output()
        .expect("start Windows resource compiler");
    assert!(
        result.status.success(),
        "icon resource compilation failed: {} {}",
        String::from_utf8_lossy(&result.stdout),
        String::from_utf8_lossy(&result.stderr)
    );
    println!("cargo:rustc-link-arg-bins={}", resource.display());
}

fn resource_compiler() -> Option<std::path::PathBuf> {
    use std::path::PathBuf;
    if let Some(path) = std::env::var_os("RC")
        .map(PathBuf::from)
        .filter(|p| p.is_file())
    {
        return Some(path);
    }
    if let Some(path) = std::env::var_os("PATH").and_then(|paths| {
        std::env::split_paths(&paths)
            .map(|p| p.join("rc.exe"))
            .find(|p| p.is_file())
    }) {
        return Some(path);
    }
    let mut roots = Vec::new();
    if let Some(sdk) = std::env::var_os("WindowsSdkDir") {
        roots.push(PathBuf::from(sdk));
    }
    if let Some(programs) = std::env::var_os("ProgramFiles(x86)") {
        roots.push(PathBuf::from(programs).join("Windows Kits/10"));
    }
    for root in roots {
        let Ok(entries) = std::fs::read_dir(root.join("bin")) else {
            continue;
        };
        let mut versions: Vec<_> = entries.flatten().map(|e| e.path()).collect();
        versions.sort();
        if let Some(path) = versions
            .into_iter()
            .rev()
            .map(|p| p.join("x64/rc.exe"))
            .find(|p| p.is_file())
        {
            return Some(path);
        }
    }
    None
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        println!("cargo:rustc-link-arg-bins=/EXPORT:D3D12SDKVersion,DATA");
        println!("cargo:rustc-link-arg-bins=/EXPORT:D3D12SDKPath,DATA");
        // Bogdy Menu's handshake (`src/menu_exports.rs`), looked up by name
        // in the program's export table.
        println!("cargo:rustc-link-arg-bins=/EXPORT:bogdy_engine_menu_open");
        println!("cargo:rustc-link-arg-bins=/EXPORT:bogdy_menu_hold");
        // A `winmm.dll` proxy beside the program is loaded by `mods::load_all`,
        // not while Windows starts the process: mods that read the host's
        // name then see `BOGDY_HOST_NAME` (`src/host_name.rs`).
        println!("cargo:rustc-link-arg-bins=/DELAYLOAD:winmm.dll");
        println!("cargo:rustc-link-arg-bins=delayimp.lib");
        icon_resource();
    }
    replacements();
}

/// A replacement's stage names and dxc's target profiles.
const STAGES: [(&str, &str); 4] = [("compute", "cs_6_6"), ("pixel", "ps_6_6"), ("vertex", "vs_6_6"), ("mesh", "ms_6_6")];

/// The target profile of a file named `<16 hex>.<stage>` (without its
/// extension); `None` for any other name.
fn profile(name: &str) -> Option<&'static str> {
    let (hash, stage) = name.split_once('.')?;
    if hash.len() != 16 || !hash.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)) {
        return None;
    }
    STAGES.iter().find(|(s, _)| *s == stage).map(|(_, p)| *p)
}

fn modified(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).and_then(|m| m.modified()).ok()
}

/// The newest include under `dir`, by modification time.
fn newest_include(dir: &Path, newest: &mut Option<SystemTime>) {
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            newest_include(&path, newest);
        } else if matches!(path.extension().and_then(|e| e.to_str()), Some("hlsli" | "h")) {
            *newest = (*newest).max(modified(&path));
        }
    }
}

fn dxc() -> PathBuf {
    if let Some(named) = std::env::var_os("DXC").filter(|d| !d.is_empty()) {
        return named.into();
    }
    #[cfg(windows)]
    {
        let kits = Path::new(r"C:\Program Files (x86)\Windows Kits\10\bin");
        let mut found: Vec<PathBuf> = std::fs::read_dir(kits)
            .into_iter()
            .flatten()
            .flatten()
            .map(|version| version.path().join("x64").join("dxc.exe"))
            .filter(|exe| exe.is_file())
            .collect();
        found.sort();
        if let Some(newest) = found.pop() {
            return newest;
        }
    }
    "dxc".into()
}

/// One file compiled; written beside the output and renamed, so a reader
/// never sees half a file, and on failure the old output stays.
fn compile(dxc: &Path, from: &Path, to: &Path, profile: &str) -> Result<(), String> {
    compile_in(dxc, from, None, to, profile)
}

/// [compile], with `includes` searched for `#include` (a source written
/// away from its folder).
fn compile_in(dxc: &Path, from: &Path, includes: Option<&Path>, to: &Path, profile: &str) -> Result<(), String> {
    let part = to.with_extension("dxil.part");
    let mut command = Command::new(dxc);
    command.args(["-nologo", "-T", profile, "-E", "main", "-HV", "2021", "-O3", "-Qstrip_reflect"]);
    if let Some(dir) = includes {
        command.arg("-I").arg(dir);
    }
    let run = command
        .arg(from)
        .arg("-Fo")
        .arg(&part)
        .output()
        .map_err(|e| format!("dxc ({}) did not start: {e}; name the compiler in DXC", dxc.display()))?;
    if !run.status.success() {
        return Err(format!("{}:\n{}", from.display(), String::from_utf8_lossy(&run.stderr)));
    }
    std::fs::rename(&part, to).map_err(|e| format!("{}: {e}", to.display()))
}

fn replacements() {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..");
    let shaders = repo.join("shaders");
    let sources = shaders.join("replace");
    let out = repo.join("target").join("shader-replace");
    println!("cargo:rerun-if-changed={}", shaders.display());
    println!("cargo:rerun-if-changed={}", out.display());
    println!("cargo:rerun-if-env-changed=DXC");
    let Ok(entries) = std::fs::read_dir(&sources) else {
        return;
    };
    let mut files: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    files.sort();
    std::fs::create_dir_all(&out).unwrap_or_else(|e| panic!("{}: {e}", out.display()));
    let mut include = None;
    newest_include(&shaders, &mut include);
    let mut compiler: Option<PathBuf> = None;
    let mut failed: Vec<String> = Vec::new();
    for path in &files {
        let (Some(name), Some(kind)) =
            (path.file_stem().and_then(|s| s.to_str()), path.extension().and_then(|e| e.to_str()))
        else {
            continue;
        };
        if !matches!(kind, "hlsl" | "views" | "interface") {
            continue;
        }
        let Some(profile) = profile(name) else {
            failed.push(format!("{}: not named <16 hex digits>.<compute|pixel|vertex|mesh>.{kind}", path.display()));
            continue;
        };
        let from = modified(path);
        if kind != "hlsl" {
            let to = out.join(format!("{name}.{kind}"));
            if modified(&to) < from
                && let Err(e) = std::fs::copy(path, &to)
            {
                failed.push(format!("{}: {e}", to.display()));
            }
            continue;
        }
        let to = out.join(format!("{name}.dxil"));
        if modified(&to).is_some_and(|made| Some(made) >= from && Some(made) >= include) {
            continue;
        }
        if let Err(e) = compile(compiler.get_or_insert_with(dxc), path, &to, profile) {
            failed.push(e);
        }
    }
    opaque_builds(&sources, &out, include, &mut compiler, &mut failed);
    nvidia_set_builds(&shaders.join("replace-nvidia"), &sources, &out, include, &mut compiler, &mut failed);
    assert!(failed.is_empty(), "replacement shaders:\n{}", failed.join("\n"));
}

/// VIctory Bogdy V2.1: the NVIDIA-only set, `shaders\replace-nvidia\<hash>.<stage>.hlsl`
/// (written for NVIDIA cards; each binds what the file of the same name in `shaders\replace` binds),
/// compiled into `<out>\nvidia\`. The layer reads that folder only on an NVIDIA device with
/// `BOGDY_NVIDIA_REPLACE=1` (`crates/bogdy-gpu/src/shader_replace.rs`); no other card opens it, and
/// nothing in `<out>` itself changes. Includes are searched in `sources` (the shared `.hlsli`).
fn nvidia_set_builds(
    from_dir: &Path,
    sources: &Path,
    out: &Path,
    include: Option<SystemTime>,
    compiler: &mut Option<PathBuf>,
    failed: &mut Vec<String>,
) {
    let Ok(entries) = std::fs::read_dir(from_dir) else {
        return;
    };
    let to_dir = out.join("nvidia");
    if let Err(e) = std::fs::create_dir_all(&to_dir) {
        failed.push(format!("{}: {e}", to_dir.display()));
        return;
    }
    let mut files: Vec<PathBuf> =
        entries.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "hlsl")).collect();
    files.sort();
    for path in files {
        let Some(name) = path.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        let Some(profile) = profile(name) else {
            failed.push(format!("{}: not named <16 hex digits>.<compute|pixel|vertex|mesh>.hlsl", path.display()));
            continue;
        };
        let from = modified(&path);
        let to = to_dir.join(format!("{name}.dxil"));
        if modified(&to).is_some_and(|made| Some(made) >= from && Some(made) >= include) {
            continue;
        }
        if let Err(e) = compile_in(compiler.get_or_insert_with(dxc), &path, Some(sources), &to, profile) {
            failed.push(e);
        }
    }
}

/// VIctory Bogdy V2.0: the NVIDIA build of each program of
/// [`opaque_rays::OPAQUE_RAY_PROGRAMS`], into `<out>\nvidia-opaque\` (the
/// layer takes it on an NVIDIA card only; every other card runs the build
/// beside it, unchanged). Its source is written into `OUT_DIR` and compiled
/// with the sources' folder searched for includes.
fn opaque_builds(
    sources: &Path,
    out: &Path,
    include: Option<SystemTime>,
    compiler: &mut Option<PathBuf>,
    failed: &mut Vec<String>,
) {
    let to_dir = out.join("nvidia-opaque");
    if let Err(e) = std::fs::create_dir_all(&to_dir) {
        failed.push(format!("{}: {e}", to_dir.display()));
        return;
    }
    let work = PathBuf::from(std::env::var_os("OUT_DIR").expect("cargo sets OUT_DIR")).join("nvidia-opaque");
    if let Err(e) = std::fs::create_dir_all(&work) {
        failed.push(format!("{}: {e}", work.display()));
        return;
    }
    let script = modified(Path::new(env!("CARGO_MANIFEST_DIR")).join("opaque_rays.rs").as_path());
    println!("cargo:rerun-if-changed=opaque_rays.rs");
    for hash in opaque_rays::OPAQUE_RAY_PROGRAMS {
        let name = format!("{hash}.compute");
        let path = sources.join(format!("{name}.hlsl"));
        let Some(from) = modified(&path) else {
            failed.push(format!("{}: missing (named in opaque_rays.rs)", path.display()));
            continue;
        };
        let to = to_dir.join(format!("{name}.dxil"));
        if modified(&to).is_some_and(|made| Some(made) >= Some(from) && Some(made) >= include && Some(made) >= script) {
            continue;
        }
        let source = match std::fs::read_to_string(&path) {
            Ok(s) => s,
            Err(e) => {
                failed.push(format!("{}: {e}", path.display()));
                continue;
            }
        };
        let Some(variant) = opaque_rays::opaque_variant(&source) else {
            failed.push(format!("{}: no ray query to trace opaque (opaque_rays.rs)", path.display()));
            continue;
        };
        let written = work.join(format!("{name}.hlsl"));
        if let Err(e) = std::fs::write(&written, variant) {
            failed.push(format!("{}: {e}", written.display()));
            continue;
        }
        if let Err(e) = compile_in(compiler.get_or_insert_with(dxc), &written, Some(sources), &to, "cs_6_6") {
            failed.push(e);
        }
    }
}
