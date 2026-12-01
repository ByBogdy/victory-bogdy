// SPDX-License-Identifier: GPL-3.0-or-later
//! "Analyse my PC": the rule-based recommendation and the system check, from
//! the PC's facts alone (no network). The rules follow what was measured on the
//! test PC (6-core Zen 2 + RDNA 4 16 GB: Series S + AMD FSR quality + frame
//! generation x2, 80 % texture room, ray tracing optional); every item says why
//! with a text key the page translates.

use serde::{Deserialize, Serialize};

/// What the launcher could read about the PC; `None`/0/empty: not known.
#[derive(Serialize, Deserialize, Clone, Default, Debug, PartialEq)]
#[serde(default)]
pub struct PcInfo {
    pub cpu: String,
    pub cores: u32,
    pub threads: u32,
    pub gpu: String,
    pub gpu_vendor: u32,
    pub vram_mb: u64,
    pub driver: String,
    pub ram_mb: u64,
    pub width: u32,
    pub height: u32,
    pub refresh: u32,
    pub rebar: Option<bool>,
    pub hags: Option<bool>,
    pub game_mode: Option<bool>,
    /// Free space where the versions and shader caches live (%LOCALAPPDATA%'s drive).
    pub free_disk_gb: Option<u64>,
    pub windows_build: String,
}

pub const AMD: u32 = 0x1002;
pub const NVIDIA: u32 = 0x10DE;

/// One recommended choice: the setting, its value and why (a text key).
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Pick {
    pub item: &'static str,
    pub value: String,
    pub why: &'static str,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Recommendation {
    pub picture: &'static str,
    pub fsr_quality: &'static str,
    pub framegen: &'static str,
    pub ray_tracing: bool,
    pub texture_room: u32,
    pub picks: Vec<Pick>,
    /// Warnings about the PC as a whole (text keys).
    pub notes: Vec<&'static str>,
}

/// VRAM in GiB as the rules see it; an unknown size counts as 8 GiB (the cautious middle).
fn vram_gb(pc: &PcInfo) -> u64 {
    if pc.vram_mb == 0 {
        8
    } else {
        (pc.vram_mb + 512) / 1024
    }
}

pub fn recommend(pc: &PcInfo) -> Recommendation {
    let vram = vram_gb(pc);
    let cores = pc.cores;
    let mut picks = Vec::new();
    let mut notes = Vec::new();

    // Picture: Series S + FSR is the measured best on 6 cores; the Series X scene
    // (1080p + FSR to 1440p) only with clearly more CPU and VRAM than the test PC.
    let picture = if cores >= 8 && vram >= 16 { "1080p-fsr" } else { "series-s-fsr" };
    picks.push(Pick {
        item: "picture",
        value: picture.into(),
        why: if picture == "1080p-fsr" { "why.picture.x" } else { "why.picture.s" },
    });

    let fsr_quality = if vram >= 8 { "quality" } else { "balanced" };
    picks.push(Pick {
        item: "fsr",
        value: fsr_quality.into(),
        why: if vram >= 8 { "why.fsr.quality" } else { "why.fsr.balanced" },
    });

    // Frame generation doubles the shown frames; it needs some VRAM of its own.
    let framegen = if vram < 6 { "0" } else { "2" };
    picks.push(Pick {
        item: "framegen",
        value: framegen.into(),
        why: if framegen == "0" {
            "why.fg.vram"
        } else if cores > 0 && cores <= 4 {
            "why.fg.cpu"
        } else {
            "why.fg.on"
        },
    });

    // Ray tracing stays the player's choice: optional with 12 GB or more, not below 8 GB.
    picks.push(Pick {
        item: "rt",
        value: "off".into(),
        why: if vram < 8 {
            "why.rt.no"
        } else if vram >= 12 {
            "why.rt.optional"
        } else {
            "why.rt.tight"
        },
    });

    let texture_room = match vram {
        12.. => 80,
        8..=11 => 75,
        6..=7 => 65,
        _ => 60,
    };
    picks.push(Pick {
        item: "room",
        value: texture_room.to_string(),
        why: if texture_room == 80 { "why.room.full" } else { "why.room.low" },
    });

    if cores > 0 && cores <= 4 {
        notes.push("note.cpu.limit");
    }
    if pc.ram_mb > 0 && pc.ram_mb < 15 * 1024 {
        notes.push("note.ram.low");
    }
    if pc.vram_mb == 0 {
        notes.push("note.vram.unknown");
    }
    Recommendation { picture, fsr_quality, framegen, ray_tracing: false, texture_room, picks, notes }
}

/// One line of the system check: `ok` false with a how-to-fix text key.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Check {
    pub code: &'static str,
    pub ok: bool,
    /// Known at all (an unknown check is shown, not warned about).
    pub known: bool,
    pub fix: &'static str,
}

/// The driver's first number (`32.0.21025.10016` -> 32).
fn driver_major(driver: &str) -> Option<u32> {
    driver.split('.').next()?.trim().parse().ok()
}

/// AMD and NVIDIA drivers from before 2025 report a first number below 32.
fn driver_old(pc: &PcInfo) -> Option<bool> {
    let major = driver_major(&pc.driver)?;
    match pc.gpu_vendor {
        AMD | NVIDIA => Some(major < 32),
        _ => None,
    }
}

pub const LOW_DISK_GB: u64 = 30;

pub fn system_check(pc: &PcInfo, tables_ok: bool) -> Vec<Check> {
    let known = |v: Option<bool>| (v.is_some(), v.unwrap_or(true));
    let mut out = Vec::new();
    let mut add = |code: &'static str, (is_known, ok): (bool, bool), fix: &'static str| {
        out.push(Check { code, ok, known: is_known, fix });
    };
    add("driver", known(driver_old(pc).map(|old| !old)), "fix.driver");
    add("rebar", known(pc.rebar), "fix.rebar");
    add("hags", known(pc.hags), "fix.hags");
    add("gamemode", known(pc.game_mode), "fix.gamemode");
    add("disk", known(pc.free_disk_gb.map(|gb| gb >= LOW_DISK_GB)), "fix.disk");
    add("tables", (true, tables_ok), "fix.tables");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_pc() -> PcInfo {
        // The project's test PC: Ryzen 5 3600X + RX 9060 XT 16 GB, 32 GB RAM.
        PcInfo {
            cpu: "AMD Ryzen 5 3600X 6-Core Processor".into(),
            cores: 6,
            threads: 12,
            gpu: "AMD Radeon RX 9060 XT".into(),
            gpu_vendor: AMD,
            vram_mb: 16304,
            driver: "32.0.21025.10016".into(),
            ram_mb: 32 * 1024,
            rebar: Some(true),
            hags: Some(true),
            game_mode: Some(true),
            free_disk_gb: Some(200),
            ..Default::default()
        }
    }

    #[test]
    fn the_test_pc_gets_the_measured_choice() {
        let r = recommend(&test_pc());
        assert_eq!((r.picture, r.fsr_quality, r.framegen, r.ray_tracing, r.texture_room), ("series-s-fsr", "quality", "2", false, 80));
        assert!(r.picks.iter().any(|p| p.item == "rt" && p.why == "why.rt.optional"));
        assert!(r.notes.is_empty(), "{:?}", r.notes);
    }

    #[test]
    fn little_vram_lowers_the_room_and_rules_out_ray_tracing() {
        let pc = PcInfo { vram_mb: 6 * 1024, ..test_pc() };
        let r = recommend(&pc);
        assert!(r.texture_room < 80);
        assert_eq!(r.fsr_quality, "balanced");
        assert!(r.picks.iter().any(|p| p.item == "rt" && p.why == "why.rt.no"));
        let tiny = recommend(&PcInfo { vram_mb: 4 * 1024, ..test_pc() });
        assert_eq!((tiny.framegen, tiny.texture_room), ("0", 60));
    }

    #[test]
    fn four_cores_keep_frame_generation_and_warn_of_the_cpu() {
        let r = recommend(&PcInfo { cores: 4, threads: 4, ..test_pc() });
        assert_eq!(r.framegen, "2");
        assert!(r.notes.contains(&"note.cpu.limit"));
        assert!(r.picks.iter().any(|p| p.item == "framegen" && p.why == "why.fg.cpu"));
    }

    #[test]
    fn little_ram_is_warned() {
        assert!(recommend(&PcInfo { ram_mb: 8 * 1024, ..test_pc() }).notes.contains(&"note.ram.low"));
        // 16 GB modules report a little under 16 GiB: not warned.
        assert!(!recommend(&PcInfo { ram_mb: 16 * 1024 - 300, ..test_pc() }).notes.contains(&"note.ram.low"));
    }

    #[test]
    fn a_bigger_cpu_and_card_get_the_series_x_scene() {
        assert_eq!(recommend(&PcInfo { cores: 8, threads: 16, ..test_pc() }).picture, "1080p-fsr");
        assert_eq!(recommend(&PcInfo { cores: 8, vram_mb: 12 * 1024, ..test_pc() }).picture, "series-s-fsr");
    }

    #[test]
    fn unknown_vram_is_cautious() {
        let r = recommend(&PcInfo { vram_mb: 0, ..test_pc() });
        assert_eq!(r.texture_room, 75);
        assert!(r.notes.contains(&"note.vram.unknown"));
    }

    #[test]
    fn recommended_values_are_ones_the_settings_accept() {
        for pc in [test_pc(), PcInfo { vram_mb: 4096, cores: 4, ..test_pc() }, PcInfo { cores: 16, ..test_pc() }] {
            let r = recommend(&pc);
            let allowed = |k: &str, v: &str| crate::MENU_ALLOWED.iter().any(|(key, vs)| *key == k && vs.contains(&v));
            assert!(allowed("VICTORY_MENU_PICTURE", r.picture));
            assert!(allowed("VICTORY_MENU_FSR_QUALITY", r.fsr_quality));
            assert!(allowed("VICTORY_MENU_FRAMEGEN", r.framegen));
            assert!((50..=97).contains(&r.texture_room));
        }
    }

    #[test]
    fn the_system_check_warns_with_a_fix() {
        let all_ok = system_check(&test_pc(), true);
        assert!(all_ok.iter().all(|c| c.ok && c.known), "{all_ok:?}");
        let pc = PcInfo {
            driver: "31.0.14000.1000".into(),
            rebar: Some(false),
            hags: Some(false),
            game_mode: Some(false),
            free_disk_gb: Some(12),
            ..test_pc()
        };
        let bad = system_check(&pc, false);
        assert!(bad.iter().all(|c| !c.ok && c.fix.starts_with("fix.")), "{bad:?}");
        // Unknown facts are shown as unknown, never as a problem.
        let unknown = system_check(&PcInfo { gpu_vendor: 0x8086, rebar: None, hags: None, game_mode: None, free_disk_gb: None, ..test_pc() }, true);
        assert!(unknown.iter().all(|c| c.ok));
        assert!(unknown.iter().filter(|c| !c.known).count() == 5);
    }

    #[test]
    fn driver_numbers_are_read() {
        assert_eq!(driver_major("32.0.21025.10016"), Some(32));
        assert_eq!(driver_major(""), None);
        assert_eq!(driver_old(&PcInfo { gpu_vendor: NVIDIA, driver: "32.0.15.6094".into(), ..Default::default() }), Some(false));
    }
}
