// SPDX-License-Identifier: GPL-3.0-or-later
//! The checks shown before PLAY, from facts read on this PC alone (nothing is sent).
//! All of them are warnings the player may play through, except one: a game that is
//! already running stops the start.

use serde::Serialize;

/// Free physical memory below this is warned about (MiB).
pub const LOW_FREE_RAM_MB: u64 = 6 * 1024;
/// Commit room (RAM and page file together) below this is warned about: the game commits about 9 to 12 GB.
pub const LOW_COMMIT_MB: u64 = 8 * 1024;
/// Free space on the caches' drive below this is warned about (GiB): a preparation writes
/// about a gigabyte of shaders and the page file may have to grow on the same drive.
pub const LOW_DISK_GB: u64 = 10;

/// What was read; `None`: no answer (shown as unknown, never as a problem).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Facts {
    /// A `victory-amd.exe` exists (the game, or a preparation).
    pub game_running: bool,
    pub game_folder_ok: bool,
    pub free_disk_gb: Option<u64>,
    pub free_ram_mb: Option<u64>,
    pub commit_free_mb: Option<u64>,
    /// The launcher prepared the chosen version for the mode it would start in; `None`: no version chosen.
    pub prepared: Option<bool>,
    pub driver: Option<bool>,
    /// The chosen version makes its pipelines in the game at its first start (beta.23 on):
    /// `prepared` then says whether that start has been.
    pub pipelines_in_game: bool,
    /// The DLLs such a version needs and does not have (see [`missing_dlls`]); `None`: not such a version.
    pub missing_dlls: Option<Vec<&'static str>>,
    /// Such a version runs its own preparation before this start (a new program, pipelines listed by
    /// earlier starts): said as the launcher's preparation is.
    pub prepare_first: bool,
    /// The game files the engine reads at its start; `None`: no game folder to look in.
    pub game_files: Option<GameFiles>,
    /// Whether the graphics card can run the engine (see [`gpu_supported`]); `None`: no answer (no line).
    pub gpu: Option<bool>,
}

/// Whether a graphics card can run the engine: it needs mesh shaders, so RDNA2 (Radeon RX 6000) or newer on
/// AMD. RDNA1 (Radeon RX 5000 / Pro W5000) is named outright, any card Direct3D 12 says has no mesh shaders too.
/// `None`: nothing known (no warning).
pub fn gpu_supported(name: &str, vendor: u32, mesh_shaders: Option<bool>) -> Option<bool> {
    if vendor == 0x1002 && is_rdna1(name) {
        return Some(false);
    }
    mesh_shaders
}

/// "AMD Radeon RX 5700 XT", "Radeon RX 5500M", "Radeon Pro W5700": RDNA1. "RX 580" (Polaris) is not this name
/// (and has no mesh shaders either).
fn is_rdna1(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    ["rx 5", "pro w5"].iter().any(|key| {
        n.match_indices(key).any(|(at, k)| {
            let rest = &n[at + k.len()..];
            rest.len() >= 3 && rest.as_bytes()[..3].iter().all(u8::is_ascii_digit) && !rest.as_bytes().get(3).is_some_and(u8::is_ascii_digit)
        })
    })
}

/// The size of `data\ttdb\graphics\ttdb_graphics.ttpf` in the game the engine runs (1.0.2.1).
pub const TTPF_BYTES: u64 = 34_411_776;

/// What the game folder holds of the files a start needs besides the program.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GameFiles {
    /// The size of `data\ttdb\graphics\ttdb_graphics.ttpf`; `None`: not there.
    pub ttpf_bytes: Option<u64>,
    /// `appdata0.rpf` beside `game_scarlett_master.exe`.
    pub appdata0: bool,
}

impl GameFiles {
    /// Reads them in the game folder `dir`.
    pub fn read(dir: &std::path::Path) -> GameFiles {
        let ttpf = dir.join("data").join("ttdb").join("graphics").join("ttdb_graphics.ttpf");
        GameFiles {
            ttpf_bytes: std::fs::metadata(ttpf).ok().filter(|m| m.is_file()).map(|m| m.len()),
            appdata0: dir.join("appdata0.rpf").is_file(),
        }
    }
}

/// One line: `level` is "ok", "info" (said, nothing wrong), "warn" or "block"; `value` is the
/// number the text names (GiB), when it has one.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Check {
    pub code: &'static str,
    pub level: &'static str,
    pub value: Option<u64>,
    /// The files the text names, when it names any.
    pub files: Vec<&'static str>,
}

fn line(code: &'static str, level: &'static str, value: Option<u64>) -> Check {
    Check { code, level, value, files: Vec::new() }
}

/// The DLLs a version from beta.23 carries in its folder (`dir`) and cannot do without. The Visual C++
/// ones count as there when Windows has them in `system32`.
pub fn missing_dlls(dir: &std::path::Path, system32: Option<&std::path::Path>) -> Vec<&'static str> {
    const OWN: [&str; 5] = [
        "SDL3.dll",
        "D3D12\\D3D12Core.dll",
        "fsr\\amd_fidelityfx_loader_dx12.dll",
        "fsr\\amd_fidelityfx_upscaler_dx12.dll",
        "fsr\\amd_fidelityfx_framegeneration_dx12.dll",
    ];
    const VC: [&str; 3] = ["msvcp140.dll", "vcruntime140.dll", "vcruntime140_1.dll"];
    let here = |name: &str| name.split('\\').fold(dir.to_path_buf(), |p, part| p.join(part)).is_file();
    OWN.into_iter()
        .filter(|n| !here(n))
        .chain(VC.into_iter().filter(|n| !here(n) && !system32.is_some_and(|s| s.join(n).is_file())))
        .collect()
}

/// "ok" or `bad` for an answer, "unknown" without one.
fn level(answer: Option<bool>, bad: &'static str) -> &'static str {
    match answer {
        Some(true) => "ok",
        Some(false) => bad,
        None => "unknown",
    }
}

pub fn checks(f: &Facts) -> Vec<Check> {
    let gib = |mb: Option<u64>| mb.map(|m| m / 1024);
    let mut out = vec![
        line("running", if f.game_running { "block" } else { "ok" }, None),
        line("folder", if f.game_folder_ok { "ok" } else { "warn" }, None),
        line("disk", level(f.free_disk_gb.map(|g| g >= LOW_DISK_GB), "warn"), f.free_disk_gb),
        line("ram", level(f.free_ram_mb.map(|m| m >= LOW_FREE_RAM_MB), "warn"), gib(f.free_ram_mb)),
        line("commit", level(f.commit_free_mb.map(|m| m >= LOW_COMMIT_MB), "warn"), gib(f.commit_free_mb)),
        // Not prepared is no fault: the start prepares first, and says how long it takes
        // (the launcher's preparation, or the game's own first start).
        line(if f.pipelines_in_game && !f.prepare_first { "firststart" } else { "prepared" }, level(f.prepared, "info"), None),
        line("driver", level(f.driver, "warn"), None),
    ];
    // A game folder missing a file or with another graphics table: warned (the game then
    // stops early or draws wrong), never in the way.
    if let Some(files) = &f.game_files {
        let ttpf_ok = files.ttpf_bytes == Some(TTPF_BYTES);
        out.push(line("ttpf", if ttpf_ok { "ok" } else { "warn" }, files.ttpf_bytes.filter(|_| !ttpf_ok)));
        out.push(line("appdata0", if files.appdata0 { "ok" } else { "warn" }, None));
    }
    // A card without mesh shaders (RX 5000 / RDNA1 and older): warned before PLAY, the player may still try.
    if let Some(ok) = f.gpu {
        out.push(line("gpu", if ok { "ok" } else { "warn" }, None));
    }
    // Warned and asked about before PLAY: the program closes, or loses a part, without them.
    if let Some(missing) = &f.missing_dlls {
        let mut check = line("dlls", if missing.is_empty() { "ok" } else { "warn" }, None);
        check.files = missing.clone();
        out.push(check);
    }
    out
}


#[cfg(test)]
mod tests {
    use super::*;

    fn fine() -> Facts {
        Facts {
            game_running: false,
            game_folder_ok: true,
            free_disk_gb: Some(200),
            free_ram_mb: Some(30 * 1024),
            commit_free_mb: Some(40 * 1024),
            prepared: Some(true),
            driver: Some(true),
            pipelines_in_game: false,
            missing_dlls: None,
            prepare_first: false,
            game_files: None,
            gpu: None,
        }
    }

    /// Whether the start has to stop (the page looks for the same level).
    fn blocked(checks: &[Check]) -> bool {
        checks.iter().any(|c| c.level == "block")
    }

    fn level_of(list: &[Check], code: &str) -> &'static str {
        list.iter().find(|c| c.code == code).map(|c| c.level).expect("the check")
    }

    #[test]
    fn should_say_nothing_is_wrong_when_the_pc_is_ready() {
        let list = checks(&fine());
        assert_eq!(list.len(), 7);
        assert!(list.iter().all(|c| c.level == "ok"), "{list:?}");
        assert!(!blocked(&list));
    }

    #[test]
    fn should_stop_the_start_only_when_the_game_is_already_running() {
        let running = checks(&Facts { game_running: true, ..fine() });
        assert!(blocked(&running));
        // Everything else wrong at once: warned, and the player may still play.
        let bad = checks(&Facts {
            game_running: false,
            game_folder_ok: false,
            free_disk_gb: Some(3),
            free_ram_mb: Some(2 * 1024),
            commit_free_mb: Some(4 * 1024),
            prepared: Some(false),
            driver: Some(false),
            pipelines_in_game: false,
            missing_dlls: None,
            prepare_first: false,
            game_files: None,
            gpu: Some(false),
        });
        assert!(!blocked(&bad));
        assert_eq!(level_of(&bad, "gpu"), "warn");
        for code in ["folder", "disk", "ram", "commit", "driver"] {
            assert_eq!(level_of(&bad, code), "warn", "{code}");
        }
        assert_eq!(level_of(&bad, "prepared"), "info");
    }

    #[test]
    fn should_warn_below_6_gb_free_and_below_8_gb_of_commit_room() {
        let with = |ram: u64, commit: u64| checks(&Facts { free_ram_mb: Some(ram), commit_free_mb: Some(commit), ..fine() });
        let edge = with(LOW_FREE_RAM_MB, LOW_COMMIT_MB);
        assert_eq!((level_of(&edge, "ram"), level_of(&edge, "commit")), ("ok", "ok"));
        let under = with(LOW_FREE_RAM_MB - 1, LOW_COMMIT_MB - 1);
        assert_eq!((level_of(&under, "ram"), level_of(&under, "commit")), ("warn", "warn"));
        // The numbers the page names, in GiB.
        assert_eq!(under.iter().find(|c| c.code == "commit").and_then(|c| c.value), Some(7));
        assert_eq!((LOW_FREE_RAM_MB, LOW_COMMIT_MB), (6 * 1024, 8 * 1024));
    }

    #[test]
    fn should_say_the_first_start_as_info_and_a_missing_dll_as_a_warning_when_the_version_makes_its_own_pipelines() {
        let first = checks(&Facts { pipelines_in_game: true, prepared: Some(false), missing_dlls: Some(vec!["SDL3.dll"]), ..fine() });
        assert!(!blocked(&first));
        assert!(first.iter().all(|c| c.code != "prepared"), "{first:?}");
        assert_eq!(level_of(&first, "firststart"), "info");
        assert_eq!(level_of(&first, "dlls"), "warn");
        assert_eq!(first.iter().find(|c| c.code == "dlls").map(|c| c.files.clone()), Some(vec!["SDL3.dll"]));
        let later = checks(&Facts { pipelines_in_game: true, prepared: Some(true), missing_dlls: Some(Vec::new()), ..fine() });
        assert!(later.iter().all(|c| c.level == "ok"), "{later:?}");
        assert_eq!(later.len(), 8);
        // A new program with pipelines listed already: its own preparation runs first, said as such.
        let again = checks(&Facts { pipelines_in_game: true, prepared: Some(false), prepare_first: true, missing_dlls: Some(Vec::new()), ..fine() });
        assert!(again.iter().all(|c| c.code != "firststart"), "{again:?}");
        assert_eq!(level_of(&again, "prepared"), "info");
    }

    #[test]
    fn should_show_unknown_and_not_warn_when_a_fact_could_not_be_read() {
        let list = checks(&Facts { free_disk_gb: None, free_ram_mb: None, commit_free_mb: None, prepared: None, driver: None, ..fine() });
        for code in ["disk", "ram", "commit", "prepared", "driver"] {
            assert_eq!(level_of(&list, code), "unknown", "{code}");
        }
        assert!(!blocked(&list));
    }

    #[test]
    fn should_warn_when_the_graphics_table_is_missing_or_of_another_size_or_appdata0_is_missing() {
        let good = GameFiles { ttpf_bytes: Some(TTPF_BYTES), appdata0: true };
        let ok = checks(&Facts { game_files: Some(good.clone()), ..fine() });
        assert_eq!((level_of(&ok, "ttpf"), level_of(&ok, "appdata0")), ("ok", "ok"));
        assert_eq!(ok.len(), 9);
        let missing = checks(&Facts { game_files: Some(GameFiles { ttpf_bytes: None, appdata0: false }), ..fine() });
        assert_eq!((level_of(&missing, "ttpf"), level_of(&missing, "appdata0")), ("warn", "warn"));
        assert!(!blocked(&missing));
        let other = checks(&Facts { game_files: Some(GameFiles { ttpf_bytes: Some(1234), ..good }), ..fine() });
        assert_eq!(level_of(&other, "ttpf"), "warn");
        // The size the page names.
        assert_eq!(other.iter().find(|c| c.code == "ttpf").and_then(|c| c.value), Some(1234));
        assert_eq!(TTPF_BYTES, 34_411_776);
    }

    #[test]
    fn should_warn_about_rdna1_and_cards_without_mesh_shaders_but_never_block() {
        assert_eq!(gpu_supported("AMD Radeon RX 5700 XT", 0x1002, Some(true)), Some(false), "RDNA1 by name");
        assert_eq!(gpu_supported("AMD Radeon RX 5500M", 0x1002, None), Some(false));
        assert_eq!(gpu_supported("AMD Radeon Pro W5700", 0x1002, None), Some(false));
        assert_eq!(gpu_supported("AMD Radeon RX 6600", 0x1002, Some(true)), Some(true));
        assert_eq!(gpu_supported("AMD Radeon RX 9060 XT", 0x1002, Some(true)), Some(true));
        assert_eq!(gpu_supported("Radeon RX 580 Series", 0x1002, Some(false)), Some(false), "Polaris: no mesh shaders");
        assert_eq!(gpu_supported("Radeon RX 580 Series", 0x1002, None), None, "not RDNA1 by name, nothing known");
        assert_eq!(gpu_supported("NVIDIA GeForce RTX 3060", 0x10DE, Some(true)), Some(true));
        assert_eq!(gpu_supported("NVIDIA GeForce GTX 1080", 0x10DE, Some(false)), Some(false));
        let warned = checks(&Facts { gpu: Some(false), ..fine() });
        assert_eq!(level_of(&warned, "gpu"), "warn");
        assert!(!blocked(&warned), "the player may still play");
        assert_eq!(level_of(&checks(&Facts { gpu: Some(true), ..fine() }), "gpu"), "ok");
        assert!(checks(&fine()).iter().all(|c| c.code != "gpu"), "no answer, no line");
    }

    #[test]
    fn should_name_the_dlls_a_version_lacks_and_take_the_visual_cpp_ones_from_windows() {
        let root = std::env::temp_dir().join(format!("launcher-dlls-{}", std::process::id()));
        let (dir, system) = (root.join("version"), root.join("system32"));
        for sub in [dir.join("D3D12"), dir.join("fsr"), system.clone()] {
            std::fs::create_dir_all(sub).unwrap();
        }
        assert_eq!(missing_dlls(&dir, Some(&system)).len(), 8);
        for name in ["msvcp140.dll", "vcruntime140.dll", "vcruntime140_1.dll"] {
            std::fs::write(system.join(name), b"x").unwrap();
        }
        std::fs::write(dir.join("D3D12").join("D3D12Core.dll"), b"x").unwrap();
        for name in ["loader", "upscaler", "framegeneration"] {
            std::fs::write(dir.join("fsr").join(format!("amd_fidelityfx_{name}_dx12.dll")), b"x").unwrap();
        }
        assert_eq!(missing_dlls(&dir, Some(&system)), ["SDL3.dll"]);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn should_read_the_game_files_from_the_folder() {
        let dir = std::env::temp_dir().join(format!("launcher-gamefiles-{}", std::process::id()));
        let graphics = dir.join("data").join("ttdb").join("graphics");
        std::fs::create_dir_all(&graphics).unwrap();
        assert_eq!(GameFiles::read(&dir), GameFiles { ttpf_bytes: None, appdata0: false });
        std::fs::write(graphics.join("ttdb_graphics.ttpf"), [0u8; 16]).unwrap();
        std::fs::write(dir.join("appdata0.rpf"), b"x").unwrap();
        assert_eq!(GameFiles::read(&dir), GameFiles { ttpf_bytes: Some(16), appdata0: true });
        let _ = std::fs::remove_dir_all(&dir);
    }
}