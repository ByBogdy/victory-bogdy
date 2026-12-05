//! The title's quality levels that `settings.xml` cannot hold (`VICTORY_TITLE_QUALITY=
//! name=value,...`, off unless set), put in place at load, and a probe that logs the live ones
//! (with the switch, or `VICTORY_TITLE_SETTINGS_PROBE=1` alone).
//!
//! What the title does (game_scarlett_master.exe 1.0.2.1, image offsets):
//!
//! - Its settings are one object, `rage::fwSystemSettingsCollection`, the live one at +0xc98 of
//!   the settings manager (`[[+0xaad3ce0] + 8]`); every reader asks for it through
//!   `GetCurrentSettings`, a thunk at +0x504c1b0 (`jmp +0x504c1c0`).
//! - Most graphics quality levels are enums (`directionalShadowQuality`, `textureQuality`, ...).
//!   The build has no names for enum values, so its parser leaves them out of `settings.xml`:
//!   editing the file cannot change them.
//! - When settings are set, +0x22434a0 applies the object: it copies members into the
//!   renderer's globals or calls their setters, and targets that depend on them are made again
//!   from `GetCurrentSettings()`.
//!
//! The patch: the thunk's jump goes to code of ours that calls the getter and stores the levels
//! asked for into the object it returns, and the apply function's first instructions
//! (`push rsi ; push rdi ; push rbp ; push rbx ; sub rsp, 38h`) become a jump to code of ours
//! that stores them into the object being applied (`rcx`), runs those instructions and jumps
//! back. Only enum members are offered (32-bit stores); they are never written back to
//! `settings.xml`, so nothing of this outlives the run. The thunk, the getter's first bytes and
//! the apply function's first bytes are compared before anything is written; another build is
//! left alone and said so. The caller only asks for the retail executable whose hash it checked.
//!
//! The highest value of each level is the one zeex64 gave; the title's own ranges for most of
//! them are not known (`max` 7 is a bound, not a level the title is known to have).
//!
//! From ReTerryDavis/ReVIctory `78d9dcb` by zeex64 (`crates/victory-loader/src/title_quality.rs`
//! and `crates/victory-hle/src/title_settings.rs`, GPL-3.0-or-later), as ReVictory-RDNA3
//! carries it; written again here around our own patching, the probe moved into this crate and
//! off unless asked.

use crate::code_site::rel;

/// A level that can be set: its name in the title's settings, its offset in the settings
/// object, and the highest value taken.
pub struct Knob {
    pub name: &'static str,
    pub offset: usize,
    pub max: u32,
}

/// The enum members of the settings object, at their offsets from the object.
pub const KNOBS: &[Knob] = &[
    Knob {
        name: "ambientLightingQuality",
        offset: 0x44,
        max: 7,
    },
    Knob {
        name: "directionalShadowQuality",
        offset: 0x50,
        max: 3,
    },
    Knob {
        name: "globalIlluminationQuality",
        offset: 0x58,
        max: 7,
    },
    Knob {
        name: "hairQuality",
        offset: 0x60,
        max: 7,
    },
    Knob {
        name: "lightingQuality",
        offset: 0x64,
        max: 7,
    },
    Knob {
        name: "localShadowQuality",
        offset: 0x68,
        max: 3,
    },
    Knob {
        name: "mirrorQuality",
        offset: 0x6c,
        max: 7,
    },
    Knob {
        name: "particleQuality",
        offset: 0x70,
        max: 7,
    },
    Knob {
        name: "reflectionQuality",
        offset: 0x74,
        max: 7,
    },
    Knob {
        name: "taa",
        offset: 0x7c,
        max: 2,
    },
    Knob {
        name: "tessellation",
        offset: 0x80,
        max: 7,
    },
    Knob {
        name: "textureQuality",
        offset: 0x84,
        max: 7,
    },
    Knob {
        name: "volumetricsQuality",
        offset: 0x88,
        max: 7,
    },
    Knob {
        name: "waterQuality",
        offset: 0x8c,
        max: 7,
    },
    Knob {
        name: "decalQuality",
        offset: 0xb0,
        max: 7,
    },
    Knob {
        name: "computeScratchQuality",
        offset: 0xcc,
        max: 3,
    },
    Knob {
        name: "particleLightingQuality",
        offset: 0x128,
        max: 7,
    },
    Knob {
        name: "scatteringVolumeQuality",
        offset: 0x148,
        max: 7,
    },
    Knob {
        name: "terrainQuality",
        offset: 0x16c,
        max: 7,
    },
    Knob {
        name: "terrainShadowQuality",
        offset: 0x170,
        max: 7,
    },
    Knob {
        name: "treeQuality",
        offset: 0x178,
        max: 7,
    },
    Knob {
        name: "imposterQuality",
        offset: 0x180,
        max: 7,
    },
    Knob {
        name: "volumetricsLightingQuality",
        offset: 0x190,
        max: 7,
    },
    Knob {
        name: "volumetricsRaymarchQuality",
        offset: 0x194,
        max: 3,
    },
    Knob {
        name: "waterLightingQuality",
        offset: 0x19c,
        max: 7,
    },
    Knob {
        name: "waterReflectionQuality",
        offset: 0x1ac,
        max: 7,
    },
    Knob {
        name: "waterRefractionQuality",
        offset: 0x1b0,
        max: 7,
    },
    Knob {
        name: "waterSimulationQuality",
        offset: 0x1b4,
        max: 7,
    },
    Knob {
        name: "waterTessellationQuality",
        offset: 0x1bc,
        max: 7,
    },
];

/// A store: the member's offset in the settings object and its value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Store {
    pub offset: usize,
    pub value: u32,
}

/// `name=value,name=value` (`;` too; names as in [`KNOBS`], case ignored; the last of a name
/// wins): the stores, or why not.
pub fn parse(spec: &str) -> Result<Vec<Store>, String> {
    let mut stores: Vec<Store> = Vec::new();
    for item in spec
        .split([',', ';'])
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let (name, value) = item
            .split_once('=')
            .ok_or_else(|| format!("{item}: expected name=value"))?;
        let knob = KNOBS
            .iter()
            .find(|k| k.name.eq_ignore_ascii_case(name.trim()))
            .ok_or_else(|| format!("{}: not one of the levels offered", name.trim()))?;
        let value: u32 = value
            .trim()
            .parse()
            .map_err(|_| format!("{item}: the value is not a number"))?;
        if value > knob.max {
            return Err(format!("{item}: at most {}", knob.max));
        }
        stores.retain(|s| s.offset != knob.offset);
        stores.push(Store {
            offset: knob.offset,
            value,
        });
    }
    if stores.is_empty() {
        return Err("nothing asked".into());
    }
    Ok(stores)
}

/// The name of the member at `offset`.
#[must_use]
pub fn name_of(offset: usize) -> &'static str {
    KNOBS
        .iter()
        .find(|k| k.offset == offset)
        .map_or("?", |k| k.name)
}

/// `name=value, ...` for `stores`.
#[must_use]
pub fn describe(stores: &[Store]) -> String {
    stores
        .iter()
        .map(|s| format!("{}={}", name_of(s.offset), s.value))
        .collect::<Vec<_>>()
        .join(", ")
}

/// `VICTORY_TITLE_QUALITY`: the stores asked for; `None` if unset or malformed (said why).
#[must_use]
pub fn asked() -> Option<Vec<Store>> {
    let spec = std::env::var("VICTORY_TITLE_QUALITY").ok()?;
    match parse(&spec) {
        Ok(stores) => Some(stores),
        Err(why) => {
            let levels = KNOBS.iter().map(|k| k.name).collect::<Vec<_>>().join(", ");
            tracing::warn!(spec, why, levels, "VICTORY_TITLE_QUALITY: left alone");
            None
        }
    }
}

/// Where the pieces are.
pub struct Layout {
    /// The getter's thunk (`jmp rel32` to the getter) and its bytes.
    pub thunk_at: usize,
    pub thunk: &'static [u8],
    /// The getter and its first bytes.
    pub getter_at: usize,
    pub getter_head: &'static [u8],
    /// The apply function and its first bytes; its first [`PROLOGUE`] bytes are replaced.
    pub apply_at: usize,
    pub apply_head: &'static [u8],
}

/// `push rsi ; push rdi ; push rbp ; push rbx ; sub rsp, 38h`.
pub const PROLOGUE: [u8; 8] = [0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xec, 0x38];

/// game_scarlett_master.exe 1.0.2.1.
pub const TITLE: Layout = Layout {
    // jmp +0x504c1c0
    thunk_at: 0x504_c1b0,
    thunk: &[0xe9, 0x0b, 0x00, 0x00, 0x00],
    // sub rsp, 28h ; mov rax, [+0xaad3ce0] ; lea rdx, [+0x5073a10] ; mov rcx, [rax+8] ;
    // mov rax, [rcx] ; mov rax, [rax+48h]
    getter_at: 0x504_c1c0,
    getter_head: &[
        0x48, 0x83, 0xec, 0x28, 0x48, 0x8b, 0x05, 0x15, 0x7b, 0xa8, 0x05, 0x48, 0x8d, 0x15, 0x3e,
        0x78, 0x02, 0x00, 0x48, 0x8b, 0x48, 0x08, 0x48, 0x8b, 0x01, 0x48, 0x8b, 0x40, 0x48,
    ],
    // PROLOGUE ; vmovaps [rsp+20h], xmm6 ; mov ebx, edx ; mov rsi, rcx ; test dl, dl
    apply_at: 0x224_34a0,
    apply_head: &[
        0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xec, 0x38, 0xc5, 0xf8, 0x29, 0x74, 0x24, 0x20, 0x89,
        0xd3, 0x48, 0x89, 0xce, 0x84, 0xd2,
    ],
};

/// `mov dword [base + offset], value` for each store; `modrm` 0x80 for `rax`, 0x81 for `rcx`.
fn stores_code(modrm: u8, stores: &[Store]) -> Option<Vec<u8>> {
    let mut code = Vec::with_capacity(stores.len() * 10);
    for s in stores {
        code.extend([0xc7, modrm]);
        code.extend(u32::try_from(s.offset).ok()?.to_le_bytes());
        code.extend(s.value.to_le_bytes());
    }
    Some(code)
}

/// The getter's stub at `stub`: `sub rsp, 28h ; call getter ; add rsp, 28h ; the stores into
/// [rax] ; ret` (`rax`, the settings, returned as it was).
fn getter_stub(stub: usize, getter: usize, stores: &[Store]) -> Option<Vec<u8>> {
    let mut code = vec![0x48, 0x83, 0xec, 0x28, 0xe8];
    code.extend(rel(stub + 9, getter)?);
    code.extend([0x48, 0x83, 0xc4, 0x28]);
    code.extend(stores_code(0x80, stores)?);
    code.push(0xc3);
    Some(code)
}

/// The apply function's stub at `stub`: the stores into [rcx], the prologue, `jmp` back behind
/// it.
fn apply_stub(stub: usize, apply: usize, stores: &[Store]) -> Option<Vec<u8>> {
    let mut code = stores_code(0x81, stores)?;
    code.extend(PROLOGUE);
    code.push(0xe9);
    let end = stub + code.len() + 4;
    code.extend(rel(end, apply + PROLOGUE.len())?);
    Some(code)
}

/// Whether the layout is a jump to its getter and a prologue.
fn layout_is_sound(layout: &Layout) -> bool {
    layout.thunk.len() == 5
        && layout.thunk[0] == 0xe9
        && layout.apply_head.starts_with(&PROLOGUE)
        && layout.thunk[1..5].try_into().is_ok_and(|d: [u8; 4]| {
            (layout.thunk_at + 5) as i64 + i64::from(i32::from_le_bytes(d))
                == layout.getter_at as i64
        })
}

/// Applies the patch to the image of `size` bytes at `base`.
///
/// # Safety
/// The image stays mapped and no thread runs its code yet.
#[cfg(windows)]
pub unsafe fn apply(
    base: usize,
    size: usize,
    layout: &Layout,
    stores: &[Store],
) -> crate::code_site::Patched {
    use crate::code_site::{Patched, matches, write_code};
    if !layout_is_sound(layout) {
        return Patched::Failed("the layout's sites are not a jump to its getter and a prologue");
    }
    for (at, bytes) in [
        (layout.thunk_at, layout.thunk),
        (layout.getter_at, layout.getter_head),
        (layout.apply_at, layout.apply_head),
    ] {
        // SAFETY: as the caller says.
        match unsafe { matches(base, size, at, bytes) } {
            Err(why) => return Patched::Failed(why),
            Ok(false) => return Patched::Differs,
            Ok(true) => {}
        }
    }
    let thunk = base + layout.thunk_at;
    let apply = base + layout.apply_at;
    let Some(stubs) = crate::console_insn::near(thunk) else {
        return Patched::Failed("no room for code near the title's");
    };
    let Some(getter_code) = getter_stub(stubs, base + layout.getter_at, stores) else {
        return Patched::Failed("out of reach");
    };
    let apply_stub_at = stubs + getter_code.len().next_multiple_of(16);
    let Some(apply_code) = apply_stub(apply_stub_at, apply, stores) else {
        return Patched::Failed("out of reach");
    };
    if apply_stub_at + apply_code.len() > stubs + crate::console_insn::STUBS_LEN {
        return Patched::Failed("too many levels for the room");
    }
    let (Some(to_getter), Some(to_apply)) = (rel(thunk + 5, stubs), rel(apply + 5, apply_stub_at))
    else {
        return Patched::Failed("out of reach");
    };
    let mut thunk_code = vec![0xe9];
    thunk_code.extend(to_getter);
    let mut apply_jump = vec![0xe9];
    apply_jump.extend(to_apply);
    apply_jump.extend([0x0f, 0x1f, 0x00]); // a 3-byte nop: the 8 bytes of the prologue
    // SAFETY: our own fresh code memory, which nothing runs yet (inside it, checked above); then
    // the thunk's one instruction and the prologue's whole instructions (compared above).
    unsafe {
        std::ptr::copy_nonoverlapping(getter_code.as_ptr(), stubs as *mut u8, getter_code.len());
        std::ptr::copy_nonoverlapping(
            apply_code.as_ptr(),
            apply_stub_at as *mut u8,
            apply_code.len(),
        );
        if let Err(why) = write_code(apply, &apply_jump) {
            return Patched::Failed(why);
        }
        if let Err(why) = write_code(thunk, &thunk_code) {
            return Patched::Failed(why);
        }
    }
    Patched::Done
}

/// Applies the levels `stores` to the title, a line in the log.
///
/// # Safety
/// The image of `size` bytes at `base` is the retail executable of version 1.0.2.1, stays
/// mapped, and no thread runs its code yet.
#[cfg(windows)]
pub unsafe fn apply_asked(base: usize, size: usize, stores: &[Store]) -> crate::code_site::Patched {
    use crate::code_site::Patched;
    let what = describe(stores);
    // SAFETY: as the caller says.
    let done = unsafe { apply(base, size, &TITLE, stores) };
    let site = format_args!("{:#x}, {:#x}", TITLE.thunk_at, TITLE.apply_at);
    match done {
        Patched::Done => tracing::info!(
            %site,
            levels = %what,
            "VICTORY_TITLE_QUALITY: the title's settings getter and apply changed to hold the levels asked"
        ),
        Patched::Differs => tracing::warn!(
            %site,
            "VICTORY_TITLE_QUALITY: left alone, the title's bytes there are not the ones expected (another build?)"
        ),
        Patched::Failed(why) => {
            tracing::warn!(%site, why, "VICTORY_TITLE_QUALITY: left alone, not changed");
        }
    }
    done
}

/// Whether the probe of the live levels is asked for on its own (`VICTORY_TITLE_SETTINGS_PROBE=1`).
#[must_use]
pub fn probe_asked() -> bool {
    std::env::var("VICTORY_TITLE_SETTINGS_PROBE").is_ok_and(|v| v.trim() == "1")
}

/// The probe's pieces: the manager's global, the virtual function the getter expects and what
/// it does (`lea rax, [rcx + 848h]`), and where the collection is in the manager.
const MANAGER: usize = 0xaad_3ce0;
const SETTINGS_OF: usize = 0x507_3a10;
const SETTINGS_OF_BYTES: [u8; 7] = [0x48, 0x8d, 0x81, 0x48, 0x08, 0x00, 0x00];
const COLLECTION: usize = 0x848 + 0x450;

/// `name=value` for each level, in the order of [`KNOBS`].
fn describe_levels(levels: &[u32]) -> String {
    KNOBS
        .iter()
        .zip(levels)
        .map(|(k, v)| format!("{}={v}", k.name))
        .collect::<Vec<_>>()
        .join(", ")
}

/// Logs the title's live levels when they are first there and whenever one changes, from a
/// look every 5 s; reads only. Started once.
///
/// The image at `base` is the retail executable of version 1.0.2.1 and stays mapped.
#[cfg(windows)]
pub fn probe(base: usize) {
    static STARTED: std::sync::Once = std::sync::Once::new();
    if base == 0 {
        return;
    }
    STARTED.call_once(|| {
        let spawned = std::thread::Builder::new()
            .name("victory-title-settings".into())
            .spawn(move || probe_run(base));
        if spawned.is_err() {
            tracing::warn!("title settings probe: no thread; left off");
        }
    });
}

/// `n` bytes (at most 8) at `address` of our own process, if they can be read.
#[cfg(windows)]
fn peek(address: usize, n: usize) -> Option<u64> {
    use windows_sys::Win32::System::Diagnostics::Debug::ReadProcessMemory;
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    if n > 8 || address == 0 {
        return None;
    }
    let mut value = [0u8; 8];
    // SAFETY: the kernel copies at most eight bytes into `value`, and fails where there is
    // nothing to read.
    let ok = unsafe {
        ReadProcessMemory(
            GetCurrentProcess(),
            address as *const _,
            value.as_mut_ptr().cast(),
            n,
            std::ptr::null_mut(),
        )
    };
    (ok != 0).then(|| u64::from_le_bytes(value))
}

#[cfg(windows)]
fn probe_run(base: usize) {
    let same = |at: usize, bytes: &[u8]| {
        bytes
            .iter()
            .enumerate()
            .all(|(i, &b)| peek(at + i, 1) == Some(u64::from(b)))
    };
    // The getter is compared as it was: the thunk may be ours by now, the getter is not.
    if !same(base + TITLE.getter_at, TITLE.getter_head)
        || !same(base + SETTINGS_OF, &SETTINGS_OF_BYTES)
    {
        tracing::info!(
            "title settings probe: left off, the title's getter is not the one expected (another build?)"
        );
        return;
    }
    tracing::info!("title settings probe: on, a line when the title's quality levels change");
    let collection = || {
        let holder = peek(base + MANAGER, 8)? as usize;
        let manager = peek(holder + 8, 8)? as usize;
        let vtable = peek(manager, 8)? as usize;
        let settings_of = peek(vtable + 0x48, 8)? as usize;
        (settings_of == base + SETTINGS_OF).then_some(manager + COLLECTION)
    };
    let mut last: Option<Vec<u32>> = None;
    loop {
        std::thread::sleep(std::time::Duration::from_secs(5));
        let Some(now) = collection().and_then(|c| {
            KNOBS
                .iter()
                .map(|k| peek(c + k.offset, 4).map(|v| v as u32))
                .collect::<Option<Vec<u32>>>()
        }) else {
            continue;
        };
        // Before the settings are loaded the object is zeros but for what its constructor set.
        if last.as_ref() != Some(&now) {
            if last.is_some() || now.iter().any(|&v| v != 0) {
                tracing::info!(
                    levels = %describe_levels(&now),
                    "title settings: the live quality levels (VICTORY_TITLE_QUALITY can set them)"
                );
            }
            last = Some(now);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_parse_levels_by_name_with_the_last_winning() {
        let s = parse("directionalShadowQuality=1, localshadowquality = 0").unwrap();
        assert_eq!(
            s,
            vec![
                Store {
                    offset: 0x50,
                    value: 1
                },
                Store {
                    offset: 0x68,
                    value: 0
                }
            ]
        );
        assert_eq!(
            parse("volumetricsQuality=2;volumetricsQuality=1").unwrap(),
            vec![Store {
                offset: 0x88,
                value: 1
            }]
        );
        assert_eq!(
            parse("textureQuality=7").unwrap(),
            vec![Store {
                offset: 0x84,
                value: 7
            }]
        );
        assert!(parse("textureQuality=8").is_err());
        assert!(parse("directionalShadowQuality=4").is_err());
        assert!(parse("shadows=1").is_err());
        assert!(
            parse("lodScale=1").is_err(),
            "not an enum: settings.xml holds it"
        );
        assert!(parse("").is_err());
        assert!(parse("taa").is_err());
        assert!(parse("taa=-1").is_err());
        assert_eq!(
            parse("taa=2").unwrap(),
            vec![Store {
                offset: 0x7c,
                value: 2
            }]
        );
        assert!(parse("taa=3").is_err());
        assert_eq!(
            describe(&parse("waterQuality=2,decalQuality=1").unwrap()),
            "waterQuality=2, decalQuality=1"
        );
    }

    #[test]
    fn should_take_the_rdna3_pc_quality_set() {
        let s = parse(
            "directionalShadowQuality=1,localShadowQuality=1,volumetricsQuality=2,volumetricsRaymarchQuality=0,waterQuality=2,decalQuality=1,computeScratchQuality=1",
        )
        .unwrap();
        assert_eq!(s.len(), 7);
    }

    #[test]
    fn should_keep_knobs_distinct_and_inside_the_object() {
        for (i, a) in KNOBS.iter().enumerate() {
            // The collection is 0x2a8 bytes; enums are 4-byte aligned.
            assert!(a.offset < 0x2a8 && a.offset % 4 == 0, "{}", a.name);
            assert!(
                KNOBS[i + 1..]
                    .iter()
                    .all(|b| b.offset != a.offset && b.name != a.name),
                "{}",
                a.name
            );
        }
        assert_eq!(name_of(0x84), "textureQuality");
        assert_eq!(name_of(0x85), "?");
    }

    #[test]
    fn should_find_the_titles_layout_consistent() {
        assert!(layout_is_sound(&TITLE));
        let h = TITLE.getter_head;
        let d = i32::from_le_bytes(h[7..11].try_into().unwrap());
        assert_eq!((TITLE.getter_at + 11) as i64 + i64::from(d), MANAGER as i64);
        let d = i32::from_le_bytes(h[14..18].try_into().unwrap());
        assert_eq!(
            (TITLE.getter_at + 18) as i64 + i64::from(d),
            SETTINGS_OF as i64
        );
        let levels: Vec<u32> = (0..KNOBS.len() as u32).collect();
        assert!(
            describe_levels(&levels)
                .starts_with("ambientLightingQuality=0, directionalShadowQuality=1")
        );
    }

    #[test]
    fn should_store_then_go_on_in_both_stubs() {
        let stores = [
            Store {
                offset: 0x50,
                value: 1,
            },
            Store {
                offset: 0x1ac,
                value: 0,
            },
        ];
        let g = getter_stub(0x1000, 0x2000, &stores).unwrap();
        assert_eq!(g.len(), 13 + 20 + 1);
        assert_eq!(
            0x1000 + 9 + i64::from(i32::from_le_bytes(g[5..9].try_into().unwrap())),
            0x2000
        );
        assert_eq!(&g[13..23], &[0xc7, 0x80, 0x50, 0, 0, 0, 1, 0, 0, 0]);
        assert_eq!(*g.last().unwrap(), 0xc3);
        let a = apply_stub(0x3000, 0x4000, &stores).unwrap();
        assert_eq!(&a[..10], &[0xc7, 0x81, 0x50, 0, 0, 0, 1, 0, 0, 0]);
        assert_eq!(&a[20..28], &PROLOGUE);
        let end = 0x3000 + a.len();
        assert_eq!(
            end as i64 + i64::from(i32::from_le_bytes(a[29..33].try_into().unwrap())),
            0x4008
        );
        assert!(getter_stub(0, 1 << 40, &stores).is_none());
    }

    /// End to end in memory of our own laid out as the title is.
    #[cfg(windows)]
    #[test]
    fn should_let_the_patched_title_see_the_levels() {
        use crate::code_site::Patched;
        use windows_sys::Win32::System::Memory::{
            MEM_COMMIT, MEM_RELEASE, MEM_RESERVE, PAGE_EXECUTE_READWRITE, VirtualAlloc, VirtualFree,
        };
        // At 0x100 the thunk, `jmp 0x110`; at 0x110 the getter, `lea rax, [0x800] ; ret`; at
        // 0x200 the apply function: the prologue, `add rsp, 38h ; pop rbx ; pop rbp ; pop rdi ;
        // pop rsi ; mov eax, [rcx+50h] ; ret`.
        static THUNK: [u8; 5] = [0xe9, 0x0b, 0x00, 0x00, 0x00];
        static GETTER: [u8; 8] = [0x48, 0x8d, 0x05, 0xe9, 0x06, 0x00, 0x00, 0xc3];
        static APPLY: [u8; 20] = [
            0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xec, 0x38, 0x48, 0x83, 0xc4, 0x38, 0x5b, 0x5d,
            0x5f, 0x5e, 0x8b, 0x41, 0x50, 0xc3,
        ];
        let layout = Layout {
            thunk_at: 0x100,
            thunk: &THUNK,
            getter_at: 0x110,
            getter_head: &GETTER,
            apply_at: 0x200,
            apply_head: &APPLY,
        };
        let stores = [
            Store {
                offset: 0x50,
                value: 1,
            },
            Store {
                offset: 0x68,
                value: 3,
            },
        ];
        // SAFETY: fresh memory of our own, written and run inside it.
        unsafe {
            let image = VirtualAlloc(
                std::ptr::null(),
                0x10000,
                MEM_COMMIT | MEM_RESERVE,
                PAGE_EXECUTE_READWRITE,
            ) as *mut u8;
            assert!(!image.is_null());
            std::ptr::copy_nonoverlapping(THUNK.as_ptr(), image.add(0x100), THUNK.len());
            std::ptr::copy_nonoverlapping(GETTER.as_ptr(), image.add(0x110), GETTER.len());
            std::ptr::copy_nonoverlapping(APPLY.as_ptr(), image.add(0x200), APPLY.len());
            let settings = image.add(0x800);
            let get: extern "system" fn() -> *mut u8 = std::mem::transmute(image.add(0x100));
            let apply_fn: extern "system" fn(*mut u8) -> u32 =
                std::mem::transmute(image.add(0x200));
            assert_eq!(get(), settings);
            assert_eq!(apply_fn(settings), 0);
            assert_eq!(
                apply(image as usize, 0x10000, &layout, &stores),
                Patched::Done
            );
            assert_eq!(get(), settings);
            assert_eq!(settings.add(0x50).cast::<u32>().read(), 1);
            assert_eq!(settings.add(0x68).cast::<u32>().read(), 3);
            let other = image.add(0xa00);
            assert_eq!(apply_fn(other), 1);
            assert_eq!(other.add(0x68).cast::<u32>().read(), 3);
            assert_eq!(
                apply(image as usize, 0x10000, &layout, &stores),
                Patched::Differs
            );
            VirtualFree(image.cast(), 0, MEM_RELEASE);
        }
    }
}
