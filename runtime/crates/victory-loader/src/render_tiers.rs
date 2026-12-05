//! The title's shadow, volumetric, foliage and world-distance levels, set at load (each off
//! unless set; game_scarlett_master.exe 1.0.2.1, image offsets):
//!
//! | Switch | Takes | Where |
//! |---|---|---|
//! | `VICTORY_LOW_SHADOWS` | 512, 768, 1024, 1280, 1536, 2048 | the sun's cascade size (+0x1ce8bb0; the title's tiers 1536, 1280, 2048, 4096) |
//! | `VICTORY_SHADOW_CASCADES` | 1 to 3 | the active cascade count (+0x5705b63; the title's 4) |
//! | `VICTORY_SHADOW_DIST` | low, min | the extended and 4-cascade shadow distances read as 0 (+0x5ad09fd, +0x5ad0a66) |
//! | `VICTORY_GRASS_SHADOWS` | 0, off | `shadowGrassShadows` handed 0 (+0x22436f4) |
//! | `VICTORY_SHADOW_EXTRAS` | 0, off | alpha-tinted and particle shadows off (+0x5ad0a73) |
//! | `VICTORY_LOW_VOLUMETRIC` | 1, on | volumetric/reflection maps at 128 px, 7 mips (+0x1c9bea0) |
//! | `VICTORY_VOLUMETRIC_QUALITY` | 0 to 3 (low, med, high, ultra) | volumetrics raymarch and lighting tiers (+0x22436c7, +0x22436d5) |
//! | `VICTORY_TREE_QUALITY` | 0 to 3 (low, med, high, ultra) | `treeQuality`, both calls (+0x22436ff, +0x2243715) |
//! | `VICTORY_TREE_TESS` | 0, off | tree tessellation off (+0x22436e9) |
//! | `VICTORY_FOLIAGE_TIER` | 0, low | the foliage distance tier 0 (+0x224370a) |
//! | `VICTORY_TESS_LOW` | 1, on | `tessellation` and `deepsurfaceQuality` 0 (+0x2243738) |
//! | `VICTORY_ITER_TIER` | 0, low | a subsystem's iteration-count tier 0 (+0x2243767) |
//! | `VICTORY_WORLD_DIST_SCALE` | 0.05 to 1 | the squared world LOD0/1/2 distances times the scale squared (+0x4fd06cb) |
//!
//! Most places are in the settings apply (+0x22434a0), where a member of the live settings is
//! loaded into the register handed to its setter: the load becomes a constant. Each place is
//! compared byte for byte first and left alone, said so, if it differs; the caller only asks
//! for the retail executable whose hash it checked. A value not taken is said in the log and
//! leaves the title alone.
//!
//! From VIctory-xmem `95966c7` ("13 opt-in RAGE 9 shadow, volumetric, foliage, and world LOD
//! distance switches"; `crates/victory-loader/src/detail.rs`, GPL-3.0-or-later), with its
//! `62bb91e` (1.0 taken for the world distance); places and replacement code are xmem's, checked
//! here against the executable and written again around our own patching. Fewer aliases are
//! taken than there (the shadow size only by its pixels; "off" never means "lowest").

use crate::code_site::{Site, rel};

/// +0x1ce8bb0: `GetShadowMapResolution`'s start: `push rsi ; push rdi ; push rbx ; sub rsp, 20h ;
/// mov esi, 400h ; cmp edx, 3 ; ja +0dh ; mov eax, edx ; lea r10, [tiers] ;
/// mov esi, [r10+rax*4] ; mov rdi, [rsp+60h]`.
pub const SHADOW_RES: Site = Site {
    at: 0x1ce_8bb0,
    what: "shadow map resolution",
    bytes: &[
        0x56, 0x57, 0x53, 0x48, 0x83, 0xec, 0x20, 0xbe, 0x00, 0x04, 0x00, 0x00, 0x83, 0xfa, 0x03,
        0x77, 0x0d, 0x89, 0xd0, 0x4c, 0x8d, 0x15, 0x2e, 0x64, 0x6f, 0x04, 0x41, 0x8b, 0x34, 0x82,
        0x48, 0x8b, 0x7c, 0x24, 0x60,
    ],
};

/// +0x5705b63: `mov dword [+0x84dce38], 4`, the active shadow cascade count.
pub const SHADOW_CASCADE_COUNT: Site = Site {
    at: 0x570_5b63,
    what: "shadow cascade count",
    bytes: &[0xc7, 0x05, 0xcb, 0x72, 0xdd, 0x02, 0x04, 0x00, 0x00, 0x00],
};

/// +0x5ad09fd: `vmovss xmm0, [rsi+0x1c4]`, the extended shadow distance.
pub const SHADOW_DIST_EXT: Site = Site {
    at: 0x5ad_09fd,
    what: "extended shadow distance",
    bytes: &[0xc5, 0xfa, 0x10, 0x86, 0xc4, 0x01, 0x00, 0x00],
};

/// +0x5ad0a66: `vmovss xmm0, [rsi+0xbc]`, the 4-cascade shadow distance scale.
pub const SHADOW_DIST_CASCADES: Site = Site {
    at: 0x5ad_0a66,
    what: "4-cascade shadow distance",
    bytes: &[0xc5, 0xfa, 0x10, 0x86, 0xbc, 0x00, 0x00, 0x00],
};

/// +0x22436f4: `mov ecx, [rsi+0x154]` (`shadowGrassShadows`) ; `call +0x58cb810`.
pub const SHADOW_GRASS_CALL: Site = Site {
    at: 0x224_36f4,
    what: "grass shadows",
    bytes: &[
        0x8b, 0x8e, 0x54, 0x01, 0x00, 0x00, 0xe8, 0x11, 0x81, 0x68, 0x03,
    ],
};

/// +0x5ad0a73: `mov cl, [rsi+0x150]` ; `call` ; `mov [..], al` ; `xor r9d, r9d` ;
/// `mov al, [rsi+0x159]` ; `mov [..], al` (alpha-tinted and particle shadows).
pub const SHADOW_ALPHA_PARTICLE: Site = Site {
    at: 0x5ad_0a73,
    what: "alpha-tinted and particle shadows",
    bytes: &[
        0x8a, 0x8e, 0x50, 0x01, 0x00, 0x00, 0xe8, 0xf2, 0x4e, 0x53, 0xfa, 0x88, 0x05, 0xa1, 0xc3,
        0xa0, 0x02, 0x45, 0x31, 0xc9, 0x8a, 0x86, 0x59, 0x01, 0x00, 0x00, 0x88, 0x05, 0xa1, 0xc3,
        0xa0, 0x02,
    ],
};

/// +0x1c9bea0: the volumetric/reflection map size: `128 << setg` px, `7 + setg` mips.
pub const VOLUMETRIC_RES: Site = Site {
    at: 0x1c9_bea0,
    what: "volumetric/reflection map resolution",
    bytes: &[
        0x31, 0xc0, 0x85, 0xc9, 0xb9, 0x80, 0x00, 0x00, 0x00, 0xc6, 0x05, 0xc4, 0x8b, 0x8b, 0x06,
        0x01, 0x0f, 0x9f, 0xc0, 0xc4, 0xe2, 0x79, 0xf7, 0xc9, 0x89, 0x05, 0x82, 0x57, 0x8b, 0x06,
        0x83, 0xc0, 0x07, 0x89, 0x0d, 0x61, 0x57, 0x8b, 0x06, 0x89, 0x05, 0x5f, 0x57, 0x8b, 0x06,
        0xc3,
    ],
};

/// +0x22436c7: `mov ecx, [rsi+0x194]` (`volumetricsRaymarchQuality`) ; `vzeroupper` ; `call`.
pub const VOL_RAYMARCH_CALL: Site = Site {
    at: 0x224_36c7,
    what: "volumetrics raymarch quality",
    bytes: &[
        0x8b, 0x8e, 0x94, 0x01, 0x00, 0x00, 0xc5, 0xf8, 0x77, 0xe8, 0xcb, 0x44, 0xc9, 0x03,
    ],
};

/// +0x22436d5: `mov ecx, [rsi+0x190]` (`volumetricsLightingQuality`) ; `call`.
pub const VOL_LIGHT_CALL: Site = Site {
    at: 0x224_36d5,
    what: "volumetrics lighting quality",
    bytes: &[
        0x8b, 0x8e, 0x90, 0x01, 0x00, 0x00, 0xe8, 0xd0, 0x44, 0xc9, 0x03,
    ],
};

/// +0x22436e9: `mov cl, [rsi+0x17c]` (`treeTessellationEnabled`) ; `call`.
pub const TREE_TESS_CALL: Site = Site {
    at: 0x224_36e9,
    what: "tree tessellation",
    bytes: &[
        0x8a, 0x8e, 0x7c, 0x01, 0x00, 0x00, 0xe8, 0x8c, 0x82, 0xc7, 0x03,
    ],
};

/// +0x22436ff: `mov ecx, [rsi+0x178]` (`treeQuality`) ; `call`.
pub const TREE_QUAL_1_CALL: Site = Site {
    at: 0x224_36ff,
    what: "tree quality (first)",
    bytes: &[
        0x8b, 0x8e, 0x78, 0x01, 0x00, 0x00, 0xe8, 0x66, 0x41, 0xc7, 0x03,
    ],
};

/// +0x2243715: `mov ecx, [rsi+0x178]` (`treeQuality`) ; `call`.
pub const TREE_QUAL_2_CALL: Site = Site {
    at: 0x224_3715,
    what: "tree quality (second)",
    bytes: &[
        0x8b, 0x8e, 0x78, 0x01, 0x00, 0x00, 0xe8, 0x70, 0x82, 0xc7, 0x03,
    ],
};

/// +0x224370a: `mov ecx, [rsi+0x180]` (the foliage distance tier) ; `call`.
pub const FOLIAGE_LOD_TIER: Site = Site {
    at: 0x224_370a,
    what: "foliage distance tier",
    bytes: &[
        0x8b, 0x8e, 0x80, 0x01, 0x00, 0x00, 0xe8, 0xbb, 0x41, 0xc7, 0x03,
    ],
};

/// +0x2243738: `mov ecx, [rsi+0x80]` (`tessellation`) ; `mov edx, [rsi+0xb8]`
/// (`deepsurfaceQuality`) ; `call`.
pub const TESS_DEEPSURF_CALL: Site = Site {
    at: 0x224_3738,
    what: "tessellation and deepsurface quality",
    bytes: &[
        0x8b, 0x8e, 0x80, 0x00, 0x00, 0x00, 0x8b, 0x96, 0xb8, 0x00, 0x00, 0x00, 0xe8, 0xb7, 0x42,
        0x3c, 0x00,
    ],
};

/// +0x2243767: `mov ecx, [rsi+0x60]` ; `mov edx, [rsi+0xd0]` ; `call +0x59d8fc0` (a subsystem's
/// iteration-count tier).
pub const SUBSYSTEM_ITER_TIER: Site = Site {
    at: 0x224_3767,
    what: "subsystem iteration-count tier",
    bytes: &[
        0x8b, 0x4e, 0x60, 0x8b, 0x96, 0xd0, 0x00, 0x00, 0x00, 0xe8, 0x4b, 0x58, 0x79, 0x03,
    ],
};

/// The three world LOD distances (f32), filled at run time.
const WORLD_LOD_TABLE: usize = 0x745_3e24;

/// +0x4fd06cb: `[rax+4i] = table[i]^2 * xmm0` for the world LOD0/1/2 distances, `rax` from
/// `[rdi]` (65 bytes; the function returns right after).
pub const WORLD_LOD_DIST_SCALE: Site = Site {
    at: 0x4fd_06cb,
    what: "world LOD distance scale",
    bytes: &[
        0xc5, 0xfa, 0x10, 0x0d, 0x51, 0x37, 0x48, 0x02, 0x48, 0x8b, 0x07, 0xc5, 0xf2, 0x59, 0xc9,
        0xc5, 0xf2, 0x59, 0xc8, 0xc5, 0xfa, 0x11, 0x08, 0xc5, 0xfa, 0x10, 0x0d, 0x3e, 0x37, 0x48,
        0x02, 0xc5, 0xf2, 0x59, 0xc9, 0xc5, 0xf2, 0x59, 0xc8, 0xc5, 0xfa, 0x11, 0x48, 0x04, 0xc5,
        0xfa, 0x10, 0x0d, 0x2d, 0x37, 0x48, 0x02, 0xc5, 0xf2, 0x59, 0xc9, 0xc5, 0xf2, 0x59, 0xc0,
        0xc5, 0xfa, 0x11, 0x40, 0x08,
    ],
};

/// The sun's shadow cascade sizes `VICTORY_LOW_SHADOWS` takes.
pub const SHADOW_SIZES: [u32; 6] = [512, 768, 1024, 1280, 1536, 2048];
/// What `VICTORY_SHADOW_CASCADES` takes (the title's own is 4).
pub const CASCADES: std::ops::RangeInclusive<u32> = 1..=3;
/// What `VICTORY_WORLD_DIST_SCALE` takes (1.0 is the title's own distance).
pub const WORLD_DIST_SCALE_RANGE: std::ops::RangeInclusive<f32> = 0.05..=1.0;

/// A change asked for: the switch, the place, its code and the value for the log.
pub struct Change {
    pub switch: &'static str,
    pub site: &'static Site,
    pub code: Vec<u8>,
    pub value: String,
}

/// `s` trimmed and in lower case is one of `words`.
fn one_of(s: &str, words: &[&str]) -> bool {
    words.contains(&s.trim().to_ascii_lowercase().as_str())
}

/// A tier 0 to 3, by number or by name.
pub fn parse_tier(s: &str) -> Option<u32> {
    match s.trim().to_ascii_lowercase().as_str() {
        "0" | "low" => Some(0),
        "1" | "med" | "medium" => Some(1),
        "2" | "high" => Some(2),
        "3" | "ultra" => Some(3),
        _ => None,
    }
}

/// The site's bytes with its first load (`mov ecx, [rsi+n]`, 6 bytes) made `mov ecx, value ;
/// nop`.
fn ecx_constant(site: &Site, value: u32) -> Vec<u8> {
    let mut c = site.bytes.to_vec();
    c[0] = 0xb9;
    c[1..5].copy_from_slice(&value.to_le_bytes());
    c[5] = 0x90;
    c
}

/// A byte load of 6 bytes at `at` of the site made `mov <reg8>, 0` (`opcode` 0xb1 for `cl`,
/// 0xb0 for `al`) and 4 `nop`s.
fn byte_zero(code: &mut [u8], at: usize, opcode: u8) {
    code[at..at + 6].copy_from_slice(&[opcode, 0x00, 0x90, 0x90, 0x90, 0x90]);
}

/// What goes at [`SHADOW_RES`] for a cascade size of `px`.
pub fn shadow_res_code(px: u32) -> Option<Vec<u8>> {
    let mut c = SHADOW_RES.bytes.to_vec();
    // `mov edx, tier ; jmp` over the table to `mov rdi, [rsp+60h]` (esi as set), or
    // `mov edx, tier ; mov eax, edx` and the table read as before.
    let skip = |c: &mut Vec<u8>, esi: u32| {
        c[7] = 0xbe;
        c[8..12].copy_from_slice(&esi.to_le_bytes());
        c[12..19].copy_from_slice(&[0xba, 0x01, 0x00, 0x00, 0x00, 0xeb, 0x0b]);
    };
    let tier = |c: &mut Vec<u8>, t: u8| {
        c[12..19].copy_from_slice(&[0xba, t, 0x00, 0x00, 0x00, 0x89, 0xd0]);
    };
    match px {
        512 | 768 | 1024 => skip(&mut c, px),
        1280 => tier(&mut c, 1),
        1536 => tier(&mut c, 0),
        2048 => tier(&mut c, 2),
        _ => return None,
    }
    Some(c)
}

/// What goes at [`WORLD_LOD_DIST_SCALE`] for `scale`: `mov eax, scale^2 ; vmovd xmm1, eax ;
/// vmulss xmm0, xmm0, xmm1 ; vshufps xmm0, xmm0, xmm0, 0 ; vmovups xmm1, [table] ;
/// vmulps xmm1, xmm1, xmm1 ; vmulps xmm1, xmm1, xmm0 ; mov rax, [rdi] ; vmovlps [rax], xmm1 ;
/// vextractps [rax+8], xmm1, 2`, the rest `nop`s: the three distances as before, times the
/// scale squared.
pub fn world_dist_code(scale: f32) -> Option<Vec<u8>> {
    let at = WORLD_LOD_DIST_SCALE.at;
    let mut c = Vec::with_capacity(WORLD_LOD_DIST_SCALE.bytes.len());
    c.push(0xb8);
    c.extend((scale * scale).to_bits().to_le_bytes());
    c.extend([0xc5, 0xf9, 0x6e, 0xc8]);
    c.extend([0xc5, 0xfa, 0x59, 0xc1]);
    c.extend([0xc5, 0xf8, 0xc6, 0xc0, 0x00]);
    c.extend([0xc5, 0xf8, 0x10, 0x0d]);
    c.extend(rel(at + c.len() + 4, WORLD_LOD_TABLE)?);
    c.extend([0xc5, 0xf0, 0x59, 0xc9]);
    c.extend([0xc5, 0xf0, 0x59, 0xc8]);
    c.extend([0x48, 0x8b, 0x07]);
    c.extend([0xc5, 0xf8, 0x13, 0x08]);
    c.extend([0xc4, 0xe3, 0x79, 0x17, 0x48, 0x08, 0x02]);
    c.resize(WORLD_LOD_DIST_SCALE.bytes.len(), 0x90);
    Some(c)
}

/// The changes the switches ask for, read by `get` (the environment in [`plan_asked`]), and
/// for each value not taken, the switch, the value and why.
pub fn plan(get: impl Fn(&str) -> Option<String>) -> (Vec<Change>, Vec<(&'static str, String)>) {
    let mut changes = Vec::new();
    let mut refused = Vec::new();
    let mut put = |switch: &'static str, site: &'static Site, code: Vec<u8>, value: &str| {
        changes.push(Change {
            switch,
            site,
            code,
            value: value.to_owned(),
        });
    };
    let mut refuse = |switch: &'static str, spec: String| refused.push((switch, spec));

    if let Some(spec) = get("VICTORY_LOW_SHADOWS") {
        match spec.trim().parse::<u32>().ok().and_then(shadow_res_code) {
            Some(code) => put(
                "VICTORY_LOW_SHADOWS",
                &SHADOW_RES,
                code,
                &format!("{} px", spec.trim()),
            ),
            None => refuse("VICTORY_LOW_SHADOWS", spec),
        }
    }
    if let Some(spec) = get("VICTORY_SHADOW_CASCADES") {
        match spec
            .trim()
            .parse::<u32>()
            .ok()
            .filter(|c| CASCADES.contains(c))
        {
            Some(n) => {
                let mut code = SHADOW_CASCADE_COUNT.bytes.to_vec();
                code[6..10].copy_from_slice(&n.to_le_bytes());
                put(
                    "VICTORY_SHADOW_CASCADES",
                    &SHADOW_CASCADE_COUNT,
                    code,
                    &n.to_string(),
                );
            }
            None => refuse("VICTORY_SHADOW_CASCADES", spec),
        }
    }
    if let Some(spec) = get("VICTORY_SHADOW_DIST") {
        if one_of(&spec, &["low", "min"]) {
            // vxorps xmm0, xmm0, xmm0 ; 4 nops
            let zero = vec![0xc5, 0xf8, 0x57, 0xc0, 0x90, 0x90, 0x90, 0x90];
            put("VICTORY_SHADOW_DIST", &SHADOW_DIST_EXT, zero.clone(), "min");
            put("VICTORY_SHADOW_DIST", &SHADOW_DIST_CASCADES, zero, "min");
        } else {
            refuse("VICTORY_SHADOW_DIST", spec);
        }
    }
    if let Some(spec) = get("VICTORY_GRASS_SHADOWS") {
        if one_of(&spec, &["0", "off"]) {
            let code = ecx_constant(&SHADOW_GRASS_CALL, 0);
            put("VICTORY_GRASS_SHADOWS", &SHADOW_GRASS_CALL, code, "off");
        } else {
            refuse("VICTORY_GRASS_SHADOWS", spec);
        }
    }
    if let Some(spec) = get("VICTORY_SHADOW_EXTRAS") {
        if one_of(&spec, &["0", "off"]) {
            let mut code = SHADOW_ALPHA_PARTICLE.bytes.to_vec();
            byte_zero(&mut code, 0, 0xb1);
            byte_zero(&mut code, 20, 0xb0);
            put("VICTORY_SHADOW_EXTRAS", &SHADOW_ALPHA_PARTICLE, code, "off");
        } else {
            refuse("VICTORY_SHADOW_EXTRAS", spec);
        }
    }
    if let Some(spec) = get("VICTORY_LOW_VOLUMETRIC") {
        if one_of(&spec, &["1", "on"]) {
            let mut code = VOLUMETRIC_RES.bytes.to_vec();
            // setg al -> 3 nops: al stays 0.
            code[16..19].copy_from_slice(&[0x90, 0x90, 0x90]);
            put(
                "VICTORY_LOW_VOLUMETRIC",
                &VOLUMETRIC_RES,
                code,
                "128 px, 7 mips",
            );
        } else {
            refuse("VICTORY_LOW_VOLUMETRIC", spec);
        }
    }
    if let Some(spec) = get("VICTORY_VOLUMETRIC_QUALITY") {
        match parse_tier(&spec) {
            Some(t) => {
                for site in [&VOL_RAYMARCH_CALL, &VOL_LIGHT_CALL] {
                    put(
                        "VICTORY_VOLUMETRIC_QUALITY",
                        site,
                        ecx_constant(site, t),
                        &t.to_string(),
                    );
                }
            }
            None => refuse("VICTORY_VOLUMETRIC_QUALITY", spec),
        }
    }
    if let Some(spec) = get("VICTORY_TREE_QUALITY") {
        match parse_tier(&spec) {
            Some(t) => {
                for site in [&TREE_QUAL_1_CALL, &TREE_QUAL_2_CALL] {
                    put(
                        "VICTORY_TREE_QUALITY",
                        site,
                        ecx_constant(site, t),
                        &t.to_string(),
                    );
                }
            }
            None => refuse("VICTORY_TREE_QUALITY", spec),
        }
    }
    if let Some(spec) = get("VICTORY_TREE_TESS") {
        if one_of(&spec, &["0", "off"]) {
            let mut code = TREE_TESS_CALL.bytes.to_vec();
            byte_zero(&mut code, 0, 0xb1);
            put("VICTORY_TREE_TESS", &TREE_TESS_CALL, code, "off");
        } else {
            refuse("VICTORY_TREE_TESS", spec);
        }
    }
    if let Some(spec) = get("VICTORY_FOLIAGE_TIER") {
        if one_of(&spec, &["0", "low"]) {
            let code = ecx_constant(&FOLIAGE_LOD_TIER, 0);
            put("VICTORY_FOLIAGE_TIER", &FOLIAGE_LOD_TIER, code, "0");
        } else {
            refuse("VICTORY_FOLIAGE_TIER", spec);
        }
    }
    if let Some(spec) = get("VICTORY_TESS_LOW") {
        if one_of(&spec, &["1", "on"]) {
            let mut code = TESS_DEEPSURF_CALL.bytes.to_vec();
            code[0..6].copy_from_slice(&[0xb9, 0x00, 0x00, 0x00, 0x00, 0x90]);
            code[6..12].copy_from_slice(&[0xba, 0x00, 0x00, 0x00, 0x00, 0x90]);
            put("VICTORY_TESS_LOW", &TESS_DEEPSURF_CALL, code, "0, 0");
        } else {
            refuse("VICTORY_TESS_LOW", spec);
        }
    }
    if let Some(spec) = get("VICTORY_ITER_TIER") {
        if one_of(&spec, &["0", "low"]) {
            let mut code = SUBSYSTEM_ITER_TIER.bytes.to_vec();
            // xor ecx, ecx ; xor edx, edx ; 5 nops
            code[0..9].copy_from_slice(&[0x31, 0xc9, 0x31, 0xd2, 0x90, 0x90, 0x90, 0x90, 0x90]);
            put("VICTORY_ITER_TIER", &SUBSYSTEM_ITER_TIER, code, "0");
        } else {
            refuse("VICTORY_ITER_TIER", spec);
        }
    }
    if let Some(spec) = get("VICTORY_WORLD_DIST_SCALE") {
        match spec
            .trim()
            .parse::<f32>()
            .ok()
            .filter(|s| s.is_finite() && WORLD_DIST_SCALE_RANGE.contains(s))
            .and_then(|s| Some((s, world_dist_code(s)?)))
        {
            Some((s, code)) => put(
                "VICTORY_WORLD_DIST_SCALE",
                &WORLD_LOD_DIST_SCALE,
                code,
                &format!("{s:.2}"),
            ),
            None => refuse("VICTORY_WORLD_DIST_SCALE", spec),
        }
    }
    (changes, refused)
}

/// The changes the environment asks for; each value not taken is said in the log.
#[must_use]
pub fn plan_asked() -> Vec<Change> {
    let (changes, refused) = plan(|name| std::env::var(name).ok());
    for (switch, spec) in refused {
        tracing::warn!(spec, "{switch}: not a value it takes; left alone");
    }
    changes
}

/// Makes `changes` in the image of `size` bytes at `base`, a line each in the log. How many
/// places were changed.
///
/// # Safety
/// The image is the retail executable of version 1.0.2.1, stays mapped, and no thread runs its
/// code yet.
#[cfg(windows)]
pub unsafe fn apply(base: usize, size: usize, changes: &[Change]) -> usize {
    use crate::code_site::{Patched, patch, say};
    let mut changed = 0;
    for change in changes {
        // SAFETY: the caller's promise.
        let done = unsafe { patch(base, size, change.site, &change.code) };
        say(change.switch, change.site, &change.value, done);
        changed += usize::from(done == Patched::Done);
    }
    changed
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env(pairs: &'static [(&'static str, &'static str)]) -> impl Fn(&str) -> Option<String> {
        move |name| {
            pairs
                .iter()
                .find(|(k, _)| *k == name)
                .map(|(_, v)| (*v).to_owned())
        }
    }

    const ALL: [&Site; 16] = [
        &SHADOW_RES,
        &SHADOW_CASCADE_COUNT,
        &SHADOW_DIST_EXT,
        &SHADOW_DIST_CASCADES,
        &SHADOW_GRASS_CALL,
        &SHADOW_ALPHA_PARTICLE,
        &VOLUMETRIC_RES,
        &VOL_RAYMARCH_CALL,
        &VOL_LIGHT_CALL,
        &TREE_TESS_CALL,
        &TREE_QUAL_1_CALL,
        &TREE_QUAL_2_CALL,
        &FOLIAGE_LOD_TIER,
        &TESS_DEEPSURF_CALL,
        &SUBSYSTEM_ITER_TIER,
        &WORLD_LOD_DIST_SCALE,
    ];

    #[test]
    fn should_change_nothing_when_no_switch_is_set() {
        let (changes, refused) = plan(env(&[]));
        assert!(changes.is_empty() && refused.is_empty());
    }

    #[test]
    fn should_take_the_presets_values() {
        // VIctory-xmem presets/potato.conf, every switch at its lowest.
        let (changes, refused) = plan(env(&[
            ("VICTORY_LOW_SHADOWS", "512"),
            ("VICTORY_SHADOW_CASCADES", "1"),
            ("VICTORY_SHADOW_DIST", "low"),
            ("VICTORY_GRASS_SHADOWS", "0"),
            ("VICTORY_SHADOW_EXTRAS", "0"),
            ("VICTORY_LOW_VOLUMETRIC", "1"),
            ("VICTORY_VOLUMETRIC_QUALITY", "0"),
            ("VICTORY_TREE_QUALITY", "0"),
            ("VICTORY_TREE_TESS", "0"),
            ("VICTORY_FOLIAGE_TIER", "0"),
            ("VICTORY_TESS_LOW", "1"),
            ("VICTORY_ITER_TIER", "0"),
            ("VICTORY_WORLD_DIST_SCALE", "0.25"),
        ]));
        assert!(refused.is_empty(), "{refused:?}");
        assert_eq!(changes.len(), 16);
        let mut at: Vec<usize> = changes.iter().map(|c| c.site.at).collect();
        at.sort_unstable();
        at.dedup();
        assert_eq!(at.len(), 16, "each place once");
        for c in &changes {
            assert_eq!(c.code.len(), c.site.bytes.len(), "{}", c.site.what);
            assert_ne!(c.code, c.site.bytes, "{}", c.site.what);
        }
    }

    #[test]
    fn should_refuse_values_a_switch_does_not_take() {
        let (changes, refused) = plan(env(&[
            ("VICTORY_LOW_SHADOWS", "4096"),
            ("VICTORY_SHADOW_CASCADES", "4"),
            ("VICTORY_SHADOW_DIST", "off"),
            ("VICTORY_GRASS_SHADOWS", "1"),
            ("VICTORY_SHADOW_EXTRAS", "on"),
            ("VICTORY_LOW_VOLUMETRIC", "0"),
            ("VICTORY_VOLUMETRIC_QUALITY", "4"),
            ("VICTORY_TREE_QUALITY", "x"),
            ("VICTORY_TREE_TESS", "1"),
            ("VICTORY_FOLIAGE_TIER", "1"),
            ("VICTORY_TESS_LOW", "0"),
            ("VICTORY_ITER_TIER", "2"),
            ("VICTORY_WORLD_DIST_SCALE", "1.5"),
        ]));
        assert!(changes.is_empty());
        assert_eq!(refused.len(), 13);
    }

    #[test]
    fn should_parse_tiers_by_number_and_name() {
        assert_eq!(parse_tier("0"), Some(0));
        assert_eq!(parse_tier(" High "), Some(2));
        assert_eq!(parse_tier("ultra"), Some(3));
        assert_eq!(parse_tier("4"), None);
        assert_eq!(parse_tier(""), None);
        let (changes, _) = plan(env(&[("VICTORY_WORLD_DIST_SCALE", "1")]));
        assert_eq!(changes.len(), 1, "1.0, the title's own distance, is taken");
        let (changes, _) = plan(env(&[("VICTORY_WORLD_DIST_SCALE", "0.04")]));
        assert!(changes.is_empty());
    }

    #[test]
    fn should_load_constants_where_the_title_loaded_its_settings() {
        for site in [
            &SHADOW_GRASS_CALL,
            &VOL_RAYMARCH_CALL,
            &VOL_LIGHT_CALL,
            &TREE_QUAL_1_CALL,
            &TREE_QUAL_2_CALL,
            &FOLIAGE_LOD_TIER,
        ] {
            // mov ecx, [rsi+disp32]
            assert_eq!(site.bytes[..2], [0x8b, 0x8e], "{}", site.what);
            let c = ecx_constant(site, 2);
            assert_eq!(c[..6], [0xb9, 2, 0, 0, 0, 0x90]);
            assert_eq!(c[6..], site.bytes[6..], "the call stays");
        }
        // Byte loads: mov cl / al, [rsi+disp32].
        assert_eq!(TREE_TESS_CALL.bytes[..2], [0x8a, 0x8e]);
        assert_eq!(SHADOW_ALPHA_PARTICLE.bytes[..2], [0x8a, 0x8e]);
        assert_eq!(SHADOW_ALPHA_PARTICLE.bytes[20..22], [0x8a, 0x86]);
        // setg al, the bit the size and mips are made of.
        assert_eq!(VOLUMETRIC_RES.bytes[16..19], [0x0f, 0x9f, 0xc0]);
    }

    #[test]
    fn should_size_the_shadows_as_asked() {
        for px in [512u32, 768, 1024] {
            let c = shadow_res_code(px).unwrap();
            assert_eq!(c[7], 0xbe, "mov esi, px");
            assert_eq!(u32::from_le_bytes(c[8..12].try_into().unwrap()), px);
            // mov edx, 1 ; jmp +0bh lands on mov rdi, [rsp+60h].
            assert_eq!(c[12..19], [0xba, 1, 0, 0, 0, 0xeb, 0x0b]);
            assert_eq!(c[19 + 0x0b..19 + 0x0b + 5], [0x48, 0x8b, 0x7c, 0x24, 0x60]);
        }
        // The title's table: 1536, 1280, 2048, 4096 by tier.
        for (px, tier) in [(1536u32, 0u8), (1280, 1), (2048, 2)] {
            let c = shadow_res_code(px).unwrap();
            assert_eq!(c[12..19], [0xba, tier, 0, 0, 0, 0x89, 0xd0]);
            assert_eq!(c[..12], SHADOW_RES.bytes[..12]);
        }
        assert_eq!(shadow_res_code(4096), None);
        assert_eq!(
            SHADOW_SIZES.map(|px| shadow_res_code(px).is_some()),
            [true; 6]
        );
    }

    #[test]
    fn should_scale_the_world_distances_from_the_same_table() {
        // The title's three loads read the table at +0, +4, +8.
        for (i, end) in [8usize, 31, 52].into_iter().enumerate() {
            let b = WORLD_LOD_DIST_SCALE.bytes;
            let d = i32::from_le_bytes(b[end - 4..end].try_into().unwrap());
            assert_eq!(
                (WORLD_LOD_DIST_SCALE.at + end) as i64 + i64::from(d),
                (WORLD_LOD_TABLE + 4 * i) as i64
            );
        }
        let c = world_dist_code(0.5).unwrap();
        assert_eq!(c.len(), WORLD_LOD_DIST_SCALE.bytes.len());
        assert_eq!(f32::from_le_bytes(c[1..5].try_into().unwrap()), 0.25);
        // vmovups xmm1, [table] ends at 26.
        assert_eq!(c[18..22], [0xc5, 0xf8, 0x10, 0x0d]);
        let d = i32::from_le_bytes(c[22..26].try_into().unwrap());
        assert_eq!(
            (WORLD_LOD_DIST_SCALE.at + 26) as i64 + i64::from(d),
            WORLD_LOD_TABLE as i64
        );
        assert!(c[48..].iter().all(|&b| b == 0x90));
    }

    #[test]
    fn should_keep_each_place_apart() {
        for (i, a) in ALL.iter().enumerate() {
            for b in &ALL[i + 1..] {
                assert!(
                    a.at + a.bytes.len() <= b.at || b.at + b.bytes.len() <= a.at,
                    "{} and {}",
                    a.what,
                    b.what
                );
            }
            for d in [
                &crate::detail::LOD_SCALE,
                &crate::detail::SMALL_CULL,
                &crate::detail::VEHICLE_LOD_BIAS,
            ] {
                assert!(a.at + a.bytes.len() <= d.at || d.at + d.bytes.len() <= a.at);
            }
        }
    }
}
