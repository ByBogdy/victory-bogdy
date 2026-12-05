//! The title's world detail and culling settings, set at load (each off unless set):
//!
//! - `VICTORY_LOD_SCALE=<0.4 to 1>`: how far detailed models are drawn,
//!   `clamp(scale, 0, 1) * 950 + 50` metres (1.0: 1,000 m; 0.5: 525 m).
//! - `VICTORY_SMALL_CULL=<0.25 to 16>`: the small-object cull threshold (the title's own 1.0;
//!   higher culls small objects sooner).
//! - `VICTORY_VEHICLE_LOD_BIAS=<-2 to 4>`: the vehicle LOD bias (the title's own 0.0; higher
//!   picks lower vehicle models sooner).
//!
//! What the title does (game_scarlett_master.exe 1.0.2.1, image offsets): its settings apply
//! (+0x22434a0) copies `lodScale` from the live settings (`[rsi+0xd4]`) into the global
//! +0xa15e200 at +0x224360a and hands the same value in `xmm0` to +0x5edebc0, which stores
//! `clamp(s, 0, 1) * 950 + 50` (`vminss`, `vcmpltss`/`vandnps`, `vfmadd213ss` with the
//! constants 1.0, 950.0 and 50.0) into +0x6b520b0, the distance in metres the world's detail
//! reaches. That happens on each apply only. Writing the scale alone afterwards, as this switch
//! did until beta.22, reaches the readers of the scale itself (+0x45f460, +0x3e579f1) but not
//! that distance. So the apply's store is changed to store the value asked for and hand it on
//! in `xmm0`, and the distance is kept with it. `smallCullThreshold` (`[rsi+0x10c]`, global
//! +0x684984c, at +0x2243651) and `vehicleLodBias` (`[rsi+0x184]`, passed to its setter
//! +0x5eef340, `vmovss [+0x8fe0850], xmm0 ; ret`, at +0x2243720) are changed the same way.
//!
//! The title stores 1.0 into the scale again later (its LOD start-up, +0x1df5040, with a
//! 16-byte store) and its tunables load writes the distance (+0x578952b), so the globals are
//! looked at once a second and put back, said in the log. Each place is compared byte for byte
//! first and left alone, said so, if it differs; and the caller only asks for the retail
//! executable whose hash it checked.
//!
//! Not known here: with the flag +0x9aa53b8 set, +0x5edebc0 takes its 950 from a tunable
//! (hash 0x62468868); the distance kept is then the one made with 950.
//!
//! From VIctory-xmem `df5e808` (`crates/victory-loader/src/detail.rs`, GPL-3.0-or-later; the
//! places after ToLIManl/VIctory-Hydra `ecbd78be7`); written again here around our own patching
//! and hold. The idea of `VICTORY_LOD_SCALE` and the scale's place are eikkapine/jaxe's
//! (`3592b6a`, GPL-3.0).

use std::ops::RangeInclusive;

use crate::code_site::{Site, rel};

/// The global the engine reads the world LOD scale from.
pub const LOD_SCALE_GLOBAL: usize = 0xa15_e200;
/// The distance in metres detailed models reach, made of the scale by [`DISTANCE_OF_SCALE`].
pub const LOD_METRES_GLOBAL: usize = 0x6b5_20b0;
/// The small-object cull threshold's global.
pub const SMALL_CULL_GLOBAL: usize = 0x684_984c;
/// The vehicle LOD bias's global, stored by [`VEHICLE_LOD_BIAS_SETTER`].
pub const VEHICLE_LOD_BIAS_GLOBAL: usize = 0x8fe_0850;
#[cfg(test)]
const DISTANCE_OF_SCALE: usize = 0x5ed_ebc0;
#[cfg(test)]
const VEHICLE_LOD_BIAS_SETTER: usize = 0x5ee_f340;

/// +0x224360a: `vmovss xmm0, [rsi+0xd4]` ; `vmovss [+0xa15e200], xmm0` (then `call +0x5edebc0`).
pub const LOD_SCALE: Site = Site {
    at: 0x224_360a,
    what: "world LOD scale and distance",
    bytes: &[
        0xc5, 0xfa, 0x10, 0x86, 0xd4, 0x00, 0x00, 0x00, // vmovss xmm0, [rsi+0xd4]
        0xc5, 0xfa, 0x11, 0x05, 0xe6, 0xab, 0xf1, 0x07, // vmovss [rip+0x7f1abe6], xmm0
    ],
};

/// +0x2243651: `vmovss xmm0, [rsi+0x10c]` ; `vmovss [+0x684984c], xmm0`.
pub const SMALL_CULL: Site = Site {
    at: 0x224_3651,
    what: "small-object cull threshold",
    bytes: &[
        0xc5, 0xfa, 0x10, 0x86, 0x0c, 0x01, 0x00, 0x00, // vmovss xmm0, [rsi+0x10c]
        0xc5, 0xfa, 0x11, 0x05, 0xeb, 0x61, 0x60, 0x04, // vmovss [rip+0x46061eb], xmm0
    ],
};

/// +0x2243720: `vmovss xmm0, [rsi+0x184]` ; `call +0x5eef340`.
pub const VEHICLE_LOD_BIAS: Site = Site {
    at: 0x224_3720,
    what: "vehicle LOD bias",
    bytes: &[
        0xc5, 0xfa, 0x10, 0x86, 0x84, 0x01, 0x00, 0x00, // vmovss xmm0, [rsi+0x184]
        0xe8, 0x13, 0xbc, 0xca, 0x03, // call +0x5eef340
    ],
};

/// What `VICTORY_LOD_SCALE` takes: below 0.4 too little is drawn to play; above 1 the title's
/// distance stays at its 1,000 m (it clamps the scale to 0 to 1).
pub const LOD_SCALE_RANGE: RangeInclusive<f32> = 0.4..=1.0;
/// What `VICTORY_SMALL_CULL` takes (VIctory-xmem's later code takes up to 128, without a
/// reason given; 16 is the bound of `df5e808`).
pub const SMALL_CULL_RANGE: RangeInclusive<f32> = 0.25..=16.0;
/// What `VICTORY_VEHICLE_LOD_BIAS` takes.
pub const VEHICLE_LOD_BIAS_RANGE: RangeInclusive<f32> = -2.0..=4.0;

/// The distance the title makes of `scale`, in metres.
#[must_use]
pub fn metres(scale: f32) -> f32 {
    scale.clamp(0.0, 1.0) * 950.0 + 50.0
}

/// A value of one of these switches: unset, empty, `0` or `off` leave the title's own
/// (`Ok(None)`); a number in `range` is taken; anything else is refused, with why.
pub fn parse(spec: &str, range: &RangeInclusive<f32>) -> Result<Option<f32>, String> {
    let s = spec.trim();
    if s.is_empty() || s == "0" || s.eq_ignore_ascii_case("off") {
        return Ok(None);
    }
    match s.parse::<f32>() {
        Ok(v) if v.is_finite() && range.contains(&v) => Ok(Some(v)),
        _ => Err(format!(
            "expected {} to {}, or 0/off for the title's own",
            range.start(),
            range.end()
        )),
    }
}

/// What the three switches ask for.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Asked {
    pub lod_scale: Option<f32>,
    pub small_cull: Option<f32>,
    pub vehicle_lod_bias: Option<f32>,
}

impl Asked {
    #[must_use]
    pub fn any(&self) -> bool {
        self.lod_scale.is_some() || self.small_cull.is_some() || self.vehicle_lod_bias.is_some()
    }
}

/// What the switches ask for, read by `get` (the environment in [`asked`]); a value refused is
/// said in the log and left out.
pub fn asked_of(get: impl Fn(&str) -> Option<String>) -> Asked {
    let one = |name: &str, range: &RangeInclusive<f32>| {
        let spec = get(name)?;
        parse(&spec, range).unwrap_or_else(|why| {
            tracing::warn!(spec, why, "{name}: left alone");
            None
        })
    };
    Asked {
        lod_scale: one("VICTORY_LOD_SCALE", &LOD_SCALE_RANGE),
        small_cull: one("VICTORY_SMALL_CULL", &SMALL_CULL_RANGE),
        vehicle_lod_bias: one("VICTORY_VEHICLE_LOD_BIAS", &VEHICLE_LOD_BIAS_RANGE),
    }
}

/// What the switches ask for in the environment.
#[must_use]
pub fn asked() -> Asked {
    asked_of(|name| std::env::var(name).ok())
}

/// What goes at [`LOD_SCALE`] (16 bytes): `mov eax, scale ; mov [+0xa15e200], eax ;
/// vmovd xmm0, eax ; nop`, so the call after it is handed the same value in `xmm0`.
#[must_use]
pub fn lod_scale_code(scale: f32) -> Option<Vec<u8>> {
    let mut c = vec![0xb8];
    c.extend(scale.to_bits().to_le_bytes());
    c.extend([0x89, 0x05]);
    c.extend(rel(LOD_SCALE.at + c.len() + 4, LOD_SCALE_GLOBAL)?);
    c.extend([0xc5, 0xf9, 0x6e, 0xc0, 0x90]);
    Some(c)
}

/// `mov dword [rip+d], value` storing to `global` from an instruction at `at`, padded with
/// `nop` to `len` bytes.
fn store_code(at: usize, global: usize, value: f32, len: usize) -> Option<Vec<u8>> {
    let mut c = vec![0xc7, 0x05];
    // The displacement counts from the end of the instruction, past its four bytes of value.
    c.extend(rel(at + c.len() + 8, global)?);
    c.extend(value.to_bits().to_le_bytes());
    c.resize(len, 0x90);
    Some(c)
}

/// What goes at [`SMALL_CULL`] (16 bytes): the threshold stored to its global.
#[must_use]
pub fn small_cull_code(threshold: f32) -> Option<Vec<u8>> {
    store_code(
        SMALL_CULL.at,
        SMALL_CULL_GLOBAL,
        threshold,
        SMALL_CULL.bytes.len(),
    )
}

/// What goes at [`VEHICLE_LOD_BIAS`] (13 bytes): the bias stored to the global its setter
/// writes, the setter not called.
#[must_use]
pub fn vehicle_lod_bias_code(bias: f32) -> Option<Vec<u8>> {
    store_code(
        VEHICLE_LOD_BIAS.at,
        VEHICLE_LOD_BIAS_GLOBAL,
        bias,
        VEHICLE_LOD_BIAS.bytes.len(),
    )
}

/// A global kept at a value: its image offset, the value, its name, and the values the title
/// itself may have there (nothing is written over anything else: the global is not yet the
/// title's number, or not this build's).
#[derive(Debug, Clone)]
pub struct Held {
    pub at: usize,
    pub value: f32,
    pub what: &'static str,
    pub title_range: RangeInclusive<f32>,
}

/// What to write over `now` for `held`: nothing when it is the value already, or not a number
/// the title would have there.
#[cfg_attr(not(windows), allow(dead_code))]
fn next(now: f32, held: &Held) -> Option<f32> {
    (held.title_range.contains(&now) && (now - held.value).abs() > 1e-4).then_some(held.value)
}

/// A change asked for: the place, its code, the value for the log, and the globals then kept.
pub struct Change {
    pub switch: &'static str,
    pub site: &'static Site,
    pub code: Vec<u8>,
    pub value: String,
    pub held: Vec<Held>,
}

/// The changes `asked` makes.
#[must_use]
pub fn plan(asked: &Asked) -> Vec<Change> {
    let mut changes = Vec::new();
    if let Some((s, code)) = asked.lod_scale.and_then(|s| Some((s, lod_scale_code(s)?))) {
        let m = metres(s);
        changes.push(Change {
            switch: "VICTORY_LOD_SCALE",
            site: &LOD_SCALE,
            code,
            value: format!("{s} ({m:.0} m)"),
            held: vec![
                Held {
                    at: LOD_SCALE_GLOBAL,
                    value: s,
                    what: "world LOD scale",
                    title_range: 0.1..=8.0,
                },
                Held {
                    at: LOD_METRES_GLOBAL,
                    value: m,
                    what: "world detail distance (m)",
                    title_range: 1.0..=100_000.0,
                },
            ],
        });
    }
    if let Some((t, code)) = asked
        .small_cull
        .and_then(|t| Some((t, small_cull_code(t)?)))
    {
        changes.push(Change {
            switch: "VICTORY_SMALL_CULL",
            site: &SMALL_CULL,
            code,
            value: format!("{t}"),
            held: vec![Held {
                at: SMALL_CULL_GLOBAL,
                value: t,
                what: "small-object cull threshold",
                title_range: 0.0..=1000.0,
            }],
        });
    }
    if let Some((b, code)) = asked
        .vehicle_lod_bias
        .and_then(|b| Some((b, vehicle_lod_bias_code(b)?)))
    {
        changes.push(Change {
            switch: "VICTORY_VEHICLE_LOD_BIAS",
            site: &VEHICLE_LOD_BIAS,
            code,
            value: format!("{b}"),
            held: vec![Held {
                at: VEHICLE_LOD_BIAS_GLOBAL,
                value: b,
                what: "vehicle LOD bias",
                title_range: -100.0..=100.0,
            }],
        });
    }
    changes
}

/// Keeps each of `held` at its value for as long as the title runs: looked at once a second,
/// put back if the title stored another, said the first times.
#[cfg(windows)]
fn hold(base: usize, held: Vec<Held>) {
    use windows_sys::Win32::System::Diagnostics::Debug::{ReadProcessMemory, WriteProcessMemory};
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    let spawned = std::thread::Builder::new()
        .name("victory-lod".into())
        .spawn(move || {
            let mut said = 0;
            loop {
                std::thread::sleep(std::time::Duration::from_secs(1));
                for h in &held {
                    let place = base + h.at;
                    let mut bytes = [0u8; 4];
                    // SAFETY: the kernel copies four bytes of the title's image, or fails.
                    let read = unsafe {
                        ReadProcessMemory(
                            GetCurrentProcess(),
                            place as *const _,
                            bytes.as_mut_ptr().cast(),
                            4,
                            std::ptr::null_mut(),
                        )
                    };
                    let was = f32::from_le_bytes(bytes);
                    let Some(value) = next(was, h).filter(|_| read != 0) else {
                        continue;
                    };
                    // SAFETY: as above; a page that cannot be written makes the call fail.
                    let done = unsafe {
                        WriteProcessMemory(
                            GetCurrentProcess(),
                            place as *const _,
                            value.to_le_bytes().as_ptr().cast(),
                            4,
                            std::ptr::null_mut(),
                        )
                    };
                    if said < 16 {
                        said += 1;
                        if done == 0 {
                            tracing::warn!(
                                what = h.what,
                                "detail: the title's number cannot be written"
                            );
                        } else {
                            tracing::info!(
                                global = format_args!("{:#x}", h.at),
                                was,
                                now = value,
                                "detail: {} put back to what was asked",
                                h.what
                            );
                        }
                    }
                }
            }
        });
    if spawned.is_err() {
        tracing::warn!("detail: no thread to keep the values asked for; the title may undo them");
    }
}

/// Applies what `asked` asks for in the image of `size` bytes at `base`, a line each in the
/// log, and keeps the globals of each place changed. How many places were changed.
///
/// # Safety
/// The image is the retail executable of version 1.0.2.1, stays mapped, and no thread runs its
/// code yet.
#[cfg(windows)]
pub unsafe fn apply(base: usize, size: usize, asked: &Asked) -> usize {
    use crate::code_site::{Patched, patch, say};
    let mut held = Vec::new();
    let mut changed = 0;
    for change in plan(asked) {
        // SAFETY: the caller's promise.
        let done = unsafe { patch(base, size, change.site, &change.code) };
        say(change.switch, change.site, &change.value, done);
        if done == Patched::Done {
            changed += 1;
            held.extend(change.held);
        }
    }
    if !held.is_empty() {
        hold(base, held);
    }
    changed
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Where the `rel32` ending at `end` of `code` placed at `at` points.
    fn target(at: usize, code: &[u8], end: usize) -> usize {
        (at as i64
            + end as i64
            + i64::from(i32::from_le_bytes(code[end - 4..end].try_into().unwrap())))
            as usize
    }

    #[test]
    fn should_take_numbers_in_range_and_leave_the_title_its_own_when_off() {
        let r = LOD_SCALE_RANGE;
        assert_eq!(parse("0.5", &r), Ok(Some(0.5)));
        assert_eq!(parse(" 1 ", &r), Ok(Some(1.0)));
        assert_eq!(parse("0.4", &r), Ok(Some(0.4)));
        for off in ["", " ", "0", "off", "OFF"] {
            assert_eq!(parse(off, &r), Ok(None), "{off:?}");
        }
        for bad in ["0.39", "1.01", "2", "-1", "nan", "inf", "x"] {
            assert!(parse(bad, &r).is_err(), "{bad}");
        }
        assert_eq!(parse("2.5", &SMALL_CULL_RANGE), Ok(Some(2.5)));
        assert!(parse("17", &SMALL_CULL_RANGE).is_err());
        assert!(parse("0.2", &SMALL_CULL_RANGE).is_err());
        assert_eq!(parse("-0.5", &VEHICLE_LOD_BIAS_RANGE), Ok(Some(-0.5)));
        assert_eq!(parse("4", &VEHICLE_LOD_BIAS_RANGE), Ok(Some(4.0)));
        assert!(parse("4.5", &VEHICLE_LOD_BIAS_RANGE).is_err());
    }

    #[test]
    fn should_read_each_switch_and_drop_refused_values() {
        let env = |pairs: &'static [(&'static str, &'static str)]| {
            move |name: &str| {
                pairs
                    .iter()
                    .find(|(k, _)| *k == name)
                    .map(|(_, v)| (*v).to_owned())
            }
        };
        assert_eq!(asked_of(env(&[])), Asked::default());
        assert!(!asked_of(env(&[])).any());
        let a = asked_of(env(&[
            ("VICTORY_LOD_SCALE", "0.85"),
            ("VICTORY_SMALL_CULL", "1.35"),
            ("VICTORY_VEHICLE_LOD_BIAS", "0.5"),
        ]));
        assert_eq!(
            a,
            Asked {
                lod_scale: Some(0.85),
                small_cull: Some(1.35),
                vehicle_lod_bias: Some(0.5)
            }
        );
        let a = asked_of(env(&[
            ("VICTORY_LOD_SCALE", "2"),
            ("VICTORY_SMALL_CULL", "off"),
        ]));
        assert!(!a.any());
    }

    #[test]
    fn should_make_the_distance_as_the_title_does() {
        assert_eq!(metres(1.0), 1000.0);
        assert_eq!(metres(0.5), 525.0);
        assert_eq!(metres(2.0), 1000.0);
        assert_eq!(metres(-1.0), 50.0);
    }

    #[test]
    fn should_name_the_titles_stores_at_each_place() {
        assert_eq!(target(LOD_SCALE.at, LOD_SCALE.bytes, 16), LOD_SCALE_GLOBAL);
        assert_eq!(
            target(SMALL_CULL.at, SMALL_CULL.bytes, 16),
            SMALL_CULL_GLOBAL
        );
        assert_eq!(
            target(VEHICLE_LOD_BIAS.at, VEHICLE_LOD_BIAS.bytes, 13),
            VEHICLE_LOD_BIAS_SETTER
        );
        // The call that makes the distance follows the scale's store directly.
        assert_eq!(
            LOD_SCALE.at + 16 + 5 + 0x03c9_b5a1,
            DISTANCE_OF_SCALE,
            "e8 a1 b5 c9 03 at +0x224361a"
        );
    }

    #[test]
    fn should_store_the_value_where_the_title_did() {
        let lod = lod_scale_code(0.35).unwrap();
        assert_eq!(lod.len(), LOD_SCALE.bytes.len());
        assert_eq!(lod[0], 0xb8);
        assert_eq!(f32::from_le_bytes(lod[1..5].try_into().unwrap()), 0.35);
        assert_eq!(lod[5..7], [0x89, 0x05]);
        assert_eq!(target(LOD_SCALE.at, &lod, 11), LOD_SCALE_GLOBAL);
        assert_eq!(
            lod[11..],
            [0xc5, 0xf9, 0x6e, 0xc0, 0x90],
            "vmovd xmm0, eax ; nop"
        );
        for (site, global, code, value) in [
            (
                &SMALL_CULL,
                SMALL_CULL_GLOBAL,
                small_cull_code(2.5).unwrap(),
                2.5,
            ),
            (
                &VEHICLE_LOD_BIAS,
                VEHICLE_LOD_BIAS_GLOBAL,
                vehicle_lod_bias_code(-0.5).unwrap(),
                -0.5,
            ),
        ] {
            assert_eq!(code.len(), site.bytes.len());
            assert_eq!(code[..2], [0xc7, 0x05], "mov dword [rip+d], imm32");
            let disp = i32::from_le_bytes(code[2..6].try_into().unwrap());
            assert_eq!((site.at as i64 + 10 + i64::from(disp)) as usize, global);
            assert_eq!(f32::from_le_bytes(code[6..10].try_into().unwrap()), value);
            assert!(code[10..].iter().all(|&b| b == 0x90));
        }
    }

    #[test]
    fn should_keep_the_scale_and_its_distance_together() {
        let changes = plan(&Asked {
            lod_scale: Some(0.5),
            ..Asked::default()
        });
        assert_eq!(changes.len(), 1);
        let held: Vec<(usize, f32)> = changes[0].held.iter().map(|h| (h.at, h.value)).collect();
        assert_eq!(held, [(LOD_SCALE_GLOBAL, 0.5), (LOD_METRES_GLOBAL, 525.0)]);
        assert_eq!(plan(&Asked::default()).len(), 0);
    }

    #[test]
    fn should_write_only_over_a_number_of_the_title_when_it_differs() {
        let h = Held {
            at: 0,
            value: 0.5,
            what: "",
            title_range: 0.1..=8.0,
        };
        assert_eq!(next(1.0, &h), Some(0.5));
        assert_eq!(next(0.5, &h), None);
        for not_a_scale in [0.0, f32::NAN, f32::INFINITY, -1.0, 1e9] {
            assert_eq!(next(not_a_scale, &h), None);
        }
    }
}
