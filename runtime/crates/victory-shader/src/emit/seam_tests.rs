//! `VICTORY_SEAM_LOADS` ([`super::seam_loads`]): accesses of several dwords
//! by title address lower, and validate, with each dword from its own page
//! when they cross one; unset, the translation is as before. These tests
//! have no host that keeps copies of title memory and their directory, so
//! what the dwords read is not run here (see `intersect_tests`).

use super::intersect_tests::build_compute_shader;
use super::{SEAM_LOADS_FOR_TESTS, Seams, parse_seams};
use crate::native::{
    ComputeIo, HwStage, NativeProgram, ResourceType, RootParam, RootType, StageIo, UsedResource,
};

/// Per thread an address loaded from a buffer (title memory by address,
/// `resource::MEMORY`), then accesses of several dwords there.
fn program(accesses: &[u32]) -> Vec<u32> {
    let mut w = vec![
        0xBE85_0380, // s_mov_b32 s5, 0
        0xF408_0202,
        0xFA00_0000, // s_load_dwordx4 s[8:11], s[4:5], 0x0
        0x3428_0083, // v_lshlrev_b32 v20, 3, v0
        0xE034_1000,
        0x8002_0214, // buffer_load_dwordx2 v[2:3], v20, s[8:11], 0 offen
    ];
    w.extend(accesses);
    w.push(0xBF81_0000); // s_endpgm
    w
}

const VECTOR: &[u32] = &[
    0xDC38_8000,
    0x047D_0002, // global_load_dwordx4 v[4:7], v[2:3], off
    0xDC34_8010,
    0x087D_0002, // global_load_dwordx2 v[8:9], v[2:3], off offset:16
    0xDC78_8000,
    0x007D_0402, // global_store_dwordx4 v[2:3], v[4:7], off
    0xDC74_8020,
    0x007D_0802, // global_store_dwordx2 v[2:3], v[8:9], off offset:32
];

const SCALAR: &[u32] = &[
    0x7E20_0502, // v_readfirstlane_b32 s16, v2
    0x7E22_0503, // v_readfirstlane_b32 s17, v3
    0xF408_0508,
    0xFA00_0000, // s_load_dwordx4 s[20:23], s[16:17], 0x0
    0x7E10_0217, // v_mov_b32 v8, s23
    0xDC70_8000,
    0x007D_0802, // global_store_dword v[2:3], v8, off
];

fn native(words: &[u32]) -> NativeProgram {
    NativeProgram {
        stage: HwStage::Cs,
        wave64: false,
        vgprs: 22,
        layout: vec![
            RootParam {
                root: RootType::Constants,
                table_offset_dwords: 0,
                sgprs: 4,
                base_register: 0,
                user_data: 0,
                slot: 0,
            },
            RootParam {
                root: RootType::Table,
                table_offset_dwords: 0,
                sgprs: 1,
                base_register: 0,
                user_data: 4,
                slot: 1,
            },
        ],
        used: vec![UsedResource {
            kind: ResourceType::Srv,
            root: RootType::Table,
            table_offset_dwords: 0,
            lower_bound: 0,
            stride: 4,
            dwords: 4,
            user_data: 4,
            slot: 1,
        }],
        io: StageIo::Cs(ComputeIo {
            rsrc2: 5 << 1,
            threads: [32, 1, 1],
        }),
        code: words.iter().flat_map(|w| w.to_le_bytes()).collect(),
    }
}

/// The DXIL of `accesses` with the switch as `mode` (`None`: unset).
fn dxil(accesses: &[u32], mode: Option<Seams>) -> Vec<u8> {
    SEAM_LOADS_FOR_TESTS.with(|c| c.set(mode));
    let built = build_compute_shader(&native(&program(accesses)));
    SEAM_LOADS_FOR_TESTS.with(|c| c.set(None));
    let (shader, _) = built.unwrap_or_else(|e| panic!("{mode:?}: {e:?}"));
    assert!(
        shader.root_srvs.contains(&super::SLOT_MEMORY),
        "{mode:?}: by address"
    );
    assert!(
        shader.root_uavs.contains(&super::SLOT_FAULTS),
        "{mode:?}: the faults"
    );
    shader.dxil
}

#[test]
fn the_switch_says_on_or_count() {
    assert_eq!(parse_seams(None, true), Seams::Off);
    assert_eq!(parse_seams(Some("0"), true), Seams::Off);
    assert_eq!(parse_seams(Some(" 1 "), false), Seams::On);
    assert_eq!(parse_seams(Some("count"), true), Seams::Count);
    // Counting needs a diagnostic build.
    assert_eq!(parse_seams(Some("count"), false), Seams::Off);
}

#[test]
fn vector_accesses_across_a_page_lower_with_each_dword_from_its_own() {
    let before = dxil(VECTOR, None);
    // Off is as unset: nothing of the switch in the translation.
    assert_eq!(dxil(VECTOR, Some(Seams::Off)), before);
    let on = dxil(VECTOR, Some(Seams::On));
    assert_ne!(on, before);
    assert!(
        on.len() > before.len(),
        "lookups per dword: {} vs {}",
        on.len(),
        before.len()
    );
    if cfg!(feature = "diagnostics") {
        let count = dxil(VECTOR, Some(Seams::Count));
        assert_ne!(count, before);
        assert!(count.len() < on.len());
    }
}

#[test]
fn scalar_pieces_across_a_page_lower_with_each_dword_from_its_own() {
    let before = dxil(SCALAR, None);
    assert_eq!(dxil(SCALAR, Some(Seams::Off)), before);
    let on = dxil(SCALAR, Some(Seams::On));
    assert!(
        on.len() > before.len(),
        "lookups per dword: {} vs {}",
        on.len(),
        before.len()
    );
}

/// The DXIL of `accesses` with `VICTORY_MEMORY_PEEL` and
/// `VICTORY_MEMORY_UINT4` as `peel` (`None`: unset) and the seam switch as
/// `seams`. From eikkapine/victory-amd PR #39.
fn peeled(accesses: &[u32], peel: Option<(u8, bool)>, seams: Option<Seams>) -> Vec<u8> {
    super::MEMORY_PEEL_FOR_TESTS.with(|c| c.set(peel));
    let out = dxil(accesses, seams);
    super::MEMORY_PEEL_FOR_TESTS.with(|c| c.set(None));
    out
}

#[test]
fn memory_peel_switch_reads_one_or_two() {
    assert_eq!(super::parse_memory_peel(None), 0);
    assert_eq!(super::parse_memory_peel(Some("0")), 0);
    assert_eq!(super::parse_memory_peel(Some(" 1 ")), 1);
    assert_eq!(super::parse_memory_peel(Some("2")), 2);
    assert_eq!(super::parse_memory_peel(Some("3")), 0);
}

#[test]
fn memory_peel_loads_lower_and_validate_and_off_is_as_before() {
    let before = dxil(VECTOR, None);
    assert_eq!(peeled(VECTOR, Some((0, false)), None), before);
    let one = peeled(VECTOR, Some((1, false)), None);
    assert_ne!(one, before);
    let two = peeled(VECTOR, Some((2, false)), None);
    assert_ne!(two, before);
    let uint4 = peeled(VECTOR, Some((2, true)), None);
    assert_ne!(uint4, two);
    // With the seam loads too.
    let both = peeled(VECTOR, Some((2, true)), Some(Seams::On));
    assert_ne!(both, uint4);
    // A program with no vector load by address is untouched.
    assert_eq!(peeled(SCALAR, Some((1, true)), None), dxil(SCALAR, None));
}
