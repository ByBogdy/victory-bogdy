// SPDX-License-Identifier: GPL-3.0-or-later
//! "Analyse my PC": the rule-based recommendation and the system check, from
//! the PC's facts alone (no network). The rules follow what was measured on the
//! test PC (6-core Zen 2 + RDNA 4 16 GB: Series S + AMD FSR quality + frame
//! generation x2, 80 % texture room, ray tracing optional); every item says why
//! with a text key the page translates.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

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
    /// The card's class the preset is for: "16" (16 GB or more), "12", "8", or "low" (under 8 GB).
    pub tier: &'static str,
    pub picture: &'static str,
    pub fsr_quality: &'static str,
    pub framegen: &'static str,
    pub ray_tracing: bool,
    pub texture_room: u32,
    /// The preset's F1 menu keys and values ([`preset_for`] writes those the chosen version takes).
    pub settings: BTreeMap<String, String>,
    pub picks: Vec<Pick>,
    /// Warnings about the PC as a whole (text keys).
    pub notes: Vec<&'static str>,
}

/// The picture settings a new player starts with, as the F1 menu's "RESET ALL TO RECOMMENDED"
/// gives them: what is played and tested on the project's own PC (6-core Zen 2, 16 GB card, 48 GB).
pub const DEFAULT_SETTINGS: &[(&str, &str)] = &[
    ("VICTORY_MENU_PICTURE", "series-s-fsr"),
    ("VICTORY_MENU_FSR_QUALITY", "quality"),
    ("VICTORY_FSR_VERSION", ""),
    ("VICTORY_MENU_FRAMEGEN", "2"),
    ("VICTORY_ANISOTROPY", "16"),
];
/// The default share of the VRAM for textures.
pub const DEFAULT_TEXTURE_ROOM: u32 = 80;

/// VRAM in GiB as the rules see it; an unknown size counts as 8 GiB (the cautious middle).
fn vram_gb(pc: &PcInfo) -> u64 {
    if pc.vram_mb == 0 {
        8
    } else {
        (pc.vram_mb + 512) / 1024
    }
}

/// RAM in GiB, rounded (modules report a little under their size); 0: not known.
fn ram_gb(pc: &PcInfo) -> u64 {
    (pc.ram_mb + 512) / 1024
}

/// The recommended preset for the PC, by its card's VRAM, with notes on its RAM and processor.
/// A recommendation, not a measurement: only the project's own PC class (the "16" tier) was
/// played, and there the preset is the defaults. Smaller cards get the same picture with more
/// VRAM left free; under 8 GB a lighter FSR mode, under 6 GB no frame generation.
pub fn recommend(pc: &PcInfo) -> Recommendation {
    let vram = vram_gb(pc);
    let cores = pc.cores;
    let mut picks = Vec::new();
    let mut notes = Vec::new();
    let tier = match vram {
        16.. => "16",
        12..=15 => "12",
        8..=11 => "8",
        _ => "low",
    };

    // Series S + FSR is the measured best on 6 cores, and the default for every card.
    let picture = "series-s-fsr";
    picks.push(Pick { item: "picture", value: picture.into(), why: "why.picture.s" });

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
        12.. => DEFAULT_TEXTURE_ROOM,
        8..=11 => 75,
        6..=7 => 65,
        _ => 60,
    };
    picks.push(Pick {
        item: "room",
        value: texture_room.to_string(),
        why: if texture_room == DEFAULT_TEXTURE_ROOM { "why.room.full" } else { "why.room.low" },
    });

    if cores > 0 && cores <= 4 {
        notes.push("note.cpu.limit");
    }
    // The game commits about 9 to 12 GB: said for 16 GB or less, and (more lightly) up to 32 GB.
    match ram_gb(pc) {
        0 => {}
        1..=16 => notes.push("note.ram.16"),
        17..=32 => notes.push("note.ram.32"),
        _ => {}
    }
    if pc.vram_mb == 0 {
        notes.push("note.vram.unknown");
    }
    // More processor and VRAM than the test PC: the Series X scene is theirs to try, not the preset.
    if cores >= 8 && vram >= 16 {
        notes.push("note.try.x");
    }
    let mut settings: BTreeMap<String, String> = DEFAULT_SETTINGS.iter().map(|(k, v)| ((*k).to_string(), (*v).to_string())).collect();
    settings.insert("VICTORY_MENU_PICTURE".into(), picture.into());
    settings.insert("VICTORY_MENU_FSR_QUALITY".into(), fsr_quality.into());
    settings.insert("VICTORY_MENU_FRAMEGEN".into(), framegen.into());
    Recommendation { tier, picture, fsr_quality, framegen, ray_tracing: false, texture_room, settings, picks, notes }
}

/// What a click on "apply" writes: the preset's keys the table takes with those values, and
/// nothing else (a version that does not know a key does not get it).
pub fn preset_for(rec: &Recommendation, table: &crate::settings::Table) -> BTreeMap<String, String> {
    rec.settings.iter().filter(|(k, v)| crate::settings::allows(table, k, v)).map(|(k, v)| (k.clone(), v.clone())).collect()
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

/// `tables_ok`: whether the player's BCPack table file is in place; `None` when the chosen
/// version carries its own (beta.23 on), and the line is left out.
pub fn system_check(pc: &PcInfo, tables_ok: Option<bool>) -> Vec<Check> {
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
    if let Some(ok) = tables_ok {
        add("tables", (true, ok), "fix.tables");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_pc() -> PcInfo {
        // The project's test PC: Ryzen 5 3600X + RX 9060 XT 16 GB, 48 GB RAM.
        PcInfo {
            cpu: "AMD Ryzen 5 3600X 6-Core Processor".into(),
            cores: 6,
            threads: 12,
            gpu: "AMD Radeon RX 9060 XT".into(),
            gpu_vendor: AMD,
            vram_mb: 16304,
            driver: "32.0.21025.10016".into(),
            ram_mb: 48 * 1024 - 200,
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
        assert_eq!(r.tier, "16");
    }

    fn defaults() -> BTreeMap<String, String> {
        DEFAULT_SETTINGS.iter().map(|(k, v)| ((*k).to_string(), (*v).to_string())).collect()
    }

    #[test]
    fn should_give_the_defaults_when_the_card_has_16_gb_or_more() {
        // The only class that was played: its preset changes nothing of a fresh install.
        for pc in [test_pc(), PcInfo { vram_mb: 24 * 1024, cores: 16, threads: 32, ram_mb: 64 * 1024, ..test_pc() }, PcInfo { ram_mb: 16 * 1024, ..test_pc() }] {
            let r = recommend(&pc);
            assert_eq!((r.tier, r.texture_room, r.ray_tracing), ("16", DEFAULT_TEXTURE_ROOM, false));
            assert_eq!(r.settings, defaults());
        }
    }

    #[test]
    fn should_name_the_tier_when_the_card_is_smaller() {
        let of = |gb: u64| recommend(&PcInfo { vram_mb: gb * 1024 - 100, ..test_pc() });
        assert_eq!((of(12).tier, of(12).texture_room), ("12", 80));
        assert_eq!(of(12).settings, defaults());
        assert_eq!((of(8).tier, of(8).texture_room, of(8).fsr_quality), ("8", 75, "quality"));
        assert_eq!((of(6).tier, of(6).settings["VICTORY_MENU_FSR_QUALITY"].as_str()), ("low", "balanced"));
        assert_eq!(of(4).settings["VICTORY_MENU_FRAMEGEN"], "0");
    }

    #[test]
    fn should_write_only_what_the_chosen_version_takes_when_the_preset_is_applied() {
        let r = recommend(&test_pc());
        // The launcher's own table takes the whole preset.
        assert_eq!(preset_for(&r, &crate::settings::table_of(crate::MENU_ALLOWED)), r.settings);
        // An older version's table: no FSR version key, and no key that is not a menu setting.
        let old = crate::settings::table_of(&[("VICTORY_MENU_PICTURE", &["series-s-fsr", "series-x"]), ("VICTORY_MENU_FRAMEGEN", &["0", "2"]), ("VICTORY_ANISOTROPY", &["", "title"])]);
        let given = preset_for(&r, &old);
        assert_eq!(given.keys().map(String::as_str).collect::<Vec<_>>(), ["VICTORY_MENU_FRAMEGEN", "VICTORY_MENU_PICTURE"]);
        assert!(preset_for(&r, &crate::settings::Table::new()).is_empty());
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
        let notes = |mb: u64| recommend(&PcInfo { ram_mb: mb, ..test_pc() }).notes;
        assert_eq!(notes(8 * 1024), ["note.ram.16"]);
        // Modules report a little under their size.
        assert_eq!(notes(16 * 1024 - 300), ["note.ram.16"]);
        assert_eq!(notes(32 * 1024 - 300), ["note.ram.32"]);
        assert_eq!(notes(24 * 1024), ["note.ram.32"]);
        assert!(notes(48 * 1024 - 300).is_empty());
        // Not read: nothing is said.
        assert!(notes(0).is_empty());
    }

    #[test]
    fn a_bigger_cpu_and_card_may_try_the_series_x_scene() {
        // Offered as a note: the preset itself stays the tested picture.
        let big = recommend(&PcInfo { cores: 8, threads: 16, ..test_pc() });
        assert_eq!((big.picture, big.notes.contains(&"note.try.x")), ("series-s-fsr", true));
        assert!(!recommend(&PcInfo { cores: 8, vram_mb: 12 * 1024, ..test_pc() }).notes.contains(&"note.try.x"));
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
            for (k, v) in &r.settings {
                assert!(allowed(k, v), "{k}={v}");
            }
        }
    }

    #[test]
    fn the_system_check_warns_with_a_fix() {
        let all_ok = system_check(&test_pc(), Some(true));
        assert!(all_ok.iter().all(|c| c.ok && c.known), "{all_ok:?}");
        // A version that carries its own tables (beta.23 on): no line for them.
        let own = system_check(&test_pc(), None);
        assert!(own.iter().all(|c| c.code != "tables") && own.len() == all_ok.len() - 1, "{own:?}");
        let pc = PcInfo {
            driver: "31.0.14000.1000".into(),
            rebar: Some(false),
            hags: Some(false),
            game_mode: Some(false),
            free_disk_gb: Some(12),
            ..test_pc()
        };
        let bad = system_check(&pc, Some(false));
        assert!(bad.iter().all(|c| !c.ok && c.fix.starts_with("fix.")), "{bad:?}");
        // Unknown facts are shown as unknown, never as a problem.
        let unknown = system_check(&PcInfo { gpu_vendor: 0x8086, rebar: None, hags: None, game_mode: None, free_disk_gb: None, ..test_pc() }, Some(true));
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
