//! Cube samples with gradients select their level by the footprint (after
//! DexNom/VIctory 921d8d3b).

use super::host::{Dispatch, Host, Root, View};
use super::intersect_tests::build_compute_shader;
use crate::native::{
    ComputeIo, HwStage, NativeProgram, ResourceType, RootParam, RootType, StageIo, UsedResource,
};
use windows::Win32::Graphics::Direct3D12::*;

/// The level is the red channel on all six faces so every sample returns
/// its selected mip directly (including the fraction with trilinear filtering).
#[test]
fn guest_cube_gradient_selects_mip_by_footprint() {
    const SIZE: usize = 64;
    const MIPS: u16 = 7;
    let mut words = vec![
        0xBE81_0380,
        0xBE83_0380, // s1, s3 = 0 (upper halves of the tables)
        0xF40C_0400,
        0xFA00_0000, // cube SRV to s[16:23] from s[0:1]
        0xF408_0300,
        0xFA00_0020, // raw output UAV to s[12:15] from s[0:1]+32
        0xF408_0601,
        0xFA00_0000, // sampler to s[24:27] from s[2:3]
        0x7E1E_0280, // v15 = 0 for output byte offsets
    ];
    let cases = [
        // image_sample_d: successive XY footprints (in texels).
        (0x22, 1.0, 0.0, 0.0),
        (0x22, 2.0, 0.0, 1.0),
        (0x22, 16.0, 0.0, 4.0),
        (0x22, 0.000001, 0.0, 0.0),
        (0x22, 0.0, 0.0, 0.0),
        // image_sample_d_cl: an instruction-specified minimum level.
        (0x23, 1.0, 3.0, 3.0),
        (0x23, 16.0, 2.0, 4.0),
        (0x23, 0.0, 2.0, 2.0),
        // image_sample_l and image_sample_lz: the level is given directly.
        (0x24, 0.0, 2.0, 2.0),
        (0x27, 0.0, 0.0, 0.0),
    ];
    for (i, &(op, footprint, lod, _)) in cases.iter().enumerate() {
        let delta = footprint / SIZE as f32;
        let mut addr = Vec::new();
        if op == 0x22 || op == 0x23 {
            addr.extend([delta, 0.0, 0.0, delta]); // derivatives along the face
        }
        addr.extend([1.5f32, 1.5, 0.0]); // positive X face, center
        if op == 0x23 || op == 0x24 {
            addr.push(lod);
        }
        for (reg, value) in addr.iter().enumerate() {
            words.extend([0x7E00_02FF | ((reg as u32) << 17), value.to_bits()]);
        }
        // MIMG, CUBE, dmask:R, v0... inputs, SRV s16, sampler s24, result v10.
        words.extend([0xF000_0118 | (op << 18), 0x00C4_0A00]);
        // buffer_store_dword v10, v15, s[12:15], 0 offen offset:i*4
        words.extend([0xE070_1000 | (i as u32 * 4), 0x8003_0A0F]);
    }
    words.push(0xBF81_0000); // s_endpgm
    let table = |slot, user_data| RootParam {
        root: RootType::Table,
        table_offset_dwords: 0,
        sgprs: 1,
        base_register: 0,
        user_data,
        slot,
    };
    let range = |kind, at, words, slot, user_data| UsedResource {
        kind,
        root: RootType::Table,
        table_offset_dwords: at,
        lower_bound: 0,
        stride: 0,
        dwords: words,
        user_data,
        slot,
    };
    let native = NativeProgram {
        stage: HwStage::Cs,
        wave64: false,
        vgprs: 16,
        layout: vec![table(0, 0), table(1, 2)],
        used: vec![
            range(ResourceType::Srv, 0, 8, 0, 0),
            range(ResourceType::Uav, 8, 4, 0, 0),
            range(ResourceType::Sampler, 0, 4, 1, 2),
        ],
        io: StageIo::Cs(ComputeIo {
            rsrc2: 3 << 1,
            threads: [1, 1, 1],
        }),
        code: words.into_iter().flat_map(u32::to_le_bytes).collect(),
    };
    let (shader, _) = build_compute_shader(&native).unwrap();
    let texels: Vec<_> = (0..6)
        .flat_map(|_| {
            (0..MIPS).flat_map(|mip| std::iter::repeat_n([f32::from(mip); 4], (SIZE >> mip).pow(2)))
        })
        .collect();
    let sampler = D3D12_SAMPLER_DESC {
        Filter: D3D12_FILTER_MIN_MAG_MIP_LINEAR,
        AddressU: D3D12_TEXTURE_ADDRESS_MODE_CLAMP,
        AddressV: D3D12_TEXTURE_ADDRESS_MODE_CLAMP,
        AddressW: D3D12_TEXTURE_ADDRESS_MODE_CLAMP,
        MaxLOD: f32::MAX,
        MaxAnisotropy: 1,
        ..Default::default()
    };
    for (name, warp) in [("WARP", true), ("hardware", false)] {
        let Ok(host) = Host::new(warp) else {
            eprintln!("no SM 6.6 {name} device; skipped");
            continue;
        };
        let (root, pso) = host.compute_pipeline(&shader).unwrap();
        let out = host
            .dispatch(
                &root,
                &pso,
                &Dispatch {
                    roots: vec![(
                        0,
                        Root::Constants(vec![0; shader.user_data_dwords() as usize]),
                    )],
                    views: &[
                        View::Cube(SIZE as u32, MIPS, &texels),
                        View::RawUav(cases.len() as u32),
                    ],
                    samplers: &[sampler],
                    groups: [1, 1, 1],
                },
            )
            .unwrap();
        let levels: Vec<_> = out[0].iter().copied().map(f32::from_bits).collect();
        let expected = cases.map(|(_, _, _, mip)| mip);
        assert_eq!(levels.as_slice(), expected, "{name}");
    }
}

/// `VICTORY_COMPUTE_LOD` and `VICTORY_CUBE_ARRAYS` on for this thread's
/// translations while held (beta12 team d; the tests below are
/// fixafail/VIctory-FixaFail-Fidelity 865614e2's).
struct Fidelity;

impl Fidelity {
    fn on() -> Fidelity {
        super::FIDELITY_FOR_TESTS.with(|c| c.set(Some(true)));
        Fidelity
    }
}

impl Drop for Fidelity {
    fn drop(&mut self) {
        super::FIDELITY_FOR_TESTS.with(|c| c.set(None));
    }
}
/// `image_sample` (implicit level) in a compute program: the level comes from
/// the coordinates' differences across the quad (four lanes 4 texels apart on
/// the positive X face: level 2), not level 0 as before
/// (docs/audit/register.md A2.11-M).
#[test]
fn a_compute_sample_takes_its_level_from_the_quad() {
    let _on = Fidelity::on();
    const SIZE: usize = 64;
    const MIPS: u16 = 7;
    let delta = 4.0 / SIZE as f32; // 4 texels between neighbouring lanes
    let words = vec![
        0xBE81_0380,
        0xBE83_0380, // s1, s3 = 0
        0xF40C_0400,
        0xFA00_0000, // cube SRV to s[16:23] from s[0:1]
        0xF408_0300,
        0xFA00_0020, // raw output UAV to s[12:15] from s[0:1]+32
        0xF408_0601,
        0xFA00_0000, // sampler to s[24:27] from s[2:3]
        0x7E08_0300, // v_mov_b32 v4, v0 (thread id)
        0x360A_0881, // v_and_b32 v5, 1, v4
        0x2C0C_0881, // v_lshrrev_b32 v6, 1, v4
        0x7E0A_0D05, // v_cvt_f32_u32 v5, v5
        0x7E0C_0D06, // v_cvt_f32_u32 v6, v6
        0x100A_0AFF,
        delta.to_bits(), // v_mul_f32 v5, delta, v5
        0x100C_0CFF,
        delta.to_bits(), // v_mul_f32 v6, delta, v6
        0x0600_0AFF,
        1.5f32.to_bits(), // v_add_f32 v0, 1.5, v5: s
        0x0602_0CFF,
        1.5f32.to_bits(), // v_add_f32 v1, 1.5, v6: t
        0x7E04_0280,      // v_mov_b32 v2, 0: the positive X face
        0xF000_0118 | (0x20 << 18),
        0x00C4_0A00, // image_sample v10, v[0:2], s[16:23], s[24:27] dmask:R cube
        0x341E_0882, // v_lshlrev_b32 v15, 2, v4
        0xE070_1000,
        0x8003_0A0F, // buffer_store_dword v10, v15, s[12:15], 0 offen
        0xBF81_0000, // s_endpgm
    ];
    let table = |slot, user_data| RootParam {
        root: RootType::Table,
        table_offset_dwords: 0,
        sgprs: 1,
        base_register: 0,
        user_data,
        slot,
    };
    let range = |kind, at, words, slot, user_data| UsedResource {
        kind,
        root: RootType::Table,
        table_offset_dwords: at,
        lower_bound: 0,
        stride: 0,
        dwords: words,
        user_data,
        slot,
    };
    let native = NativeProgram {
        stage: HwStage::Cs,
        wave64: false,
        vgprs: 16,
        layout: vec![table(0, 0), table(1, 2)],
        used: vec![
            range(ResourceType::Srv, 0, 8, 0, 0),
            range(ResourceType::Uav, 8, 4, 0, 0),
            range(ResourceType::Sampler, 0, 4, 1, 2),
        ],
        io: StageIo::Cs(ComputeIo {
            rsrc2: 3 << 1,
            threads: [4, 1, 1],
        }),
        code: words.into_iter().flat_map(u32::to_le_bytes).collect(),
    };
    let (shader, _) = build_compute_shader(&native).unwrap();
    let texels: Vec<_> = (0..6)
        .flat_map(|_| {
            (0..MIPS).flat_map(|mip| std::iter::repeat_n([f32::from(mip); 4], (SIZE >> mip).pow(2)))
        })
        .collect();
    let sampler = D3D12_SAMPLER_DESC {
        Filter: D3D12_FILTER_MIN_MAG_MIP_LINEAR,
        AddressU: D3D12_TEXTURE_ADDRESS_MODE_CLAMP,
        AddressV: D3D12_TEXTURE_ADDRESS_MODE_CLAMP,
        AddressW: D3D12_TEXTURE_ADDRESS_MODE_CLAMP,
        MaxLOD: f32::MAX,
        MaxAnisotropy: 1,
        ..Default::default()
    };
    // Cross-lane code declares WaveSize(32), which WARP refuses (valu_tests).
    for (name, warp) in [("hardware", false)] {
        let Ok(host) = Host::new(warp) else {
            eprintln!("no SM 6.6 {name} device; skipped");
            continue;
        };
        let (root, pso) = host.compute_pipeline(&shader).unwrap();
        let out = host
            .dispatch(
                &root,
                &pso,
                &Dispatch {
                    roots: vec![(
                        0,
                        Root::Constants(vec![0; shader.user_data_dwords() as usize]),
                    )],
                    views: &[View::Cube(SIZE as u32, MIPS, &texels), View::RawUav(4)],
                    samplers: &[sampler],
                    groups: [1, 1, 1],
                },
            )
            .unwrap();
        for (lane, &got) in out[0].iter().enumerate() {
            let level = f32::from_bits(got);
            assert!(
                (level - 2.0).abs() < 0.05,
                "{name} lane {lane}: level {level}, want 2"
            );
        }
    }
}

/// A cube array: the face operand is 8 × the slice + the face. Slice 1's +X
/// face (face operand 8) reads 20; slice 0 reads 10 everywhere and slice 1's
/// other faces 30. It read +X of slice 0 for any slice past the first
/// (docs/audit/register.md A2.11-C).
#[test]
fn a_cube_array_sample_reads_the_slice_its_face_operand_names() {
    let _on = Fidelity::on();
    const SIZE: usize = 4;
    let mut words = vec![
        0xBE81_0380,
        0xBE83_0380, // s1, s3 = 0
        0xF40C_0400,
        0xFA00_0000, // cube SRV to s[16:23] from s[0:1]
        0xF408_0300,
        0xFA00_0020, // raw output UAV to s[12:15] from s[0:1]+32
        0xF408_0601,
        0xFA00_0000, // sampler to s[24:27] from s[2:3]
        0x7E1E_0280, // v15 = 0
    ];
    let faces = [(8.0f32, 20.0f32), (9.0, 30.0), (0.0, 10.0), (5.0, 10.0)];
    for (i, &(face, _)) in faces.iter().enumerate() {
        for (reg, value) in [1.5f32, 1.5, face].into_iter().enumerate() {
            words.extend([0x7E00_02FF | ((reg as u32) << 17), value.to_bits()]);
        }
        // image_sample_lz v10, v[0:2], s[16:23], s[24:27] dmask:R cube
        words.extend([0xF000_0118 | (0x27 << 18), 0x00C4_0A00]);
        words.extend([0xE070_1000 | (i as u32 * 4), 0x8003_0A0F]); // store at i*4
    }
    words.push(0xBF81_0000);
    let table = |slot, user_data| RootParam {
        root: RootType::Table,
        table_offset_dwords: 0,
        sgprs: 1,
        base_register: 0,
        user_data,
        slot,
    };
    let range = |kind, at, words, slot, user_data| UsedResource {
        kind,
        root: RootType::Table,
        table_offset_dwords: at,
        lower_bound: 0,
        stride: 0,
        dwords: words,
        user_data,
        slot,
    };
    let native = NativeProgram {
        stage: HwStage::Cs,
        wave64: false,
        vgprs: 16,
        layout: vec![table(0, 0), table(1, 2)],
        used: vec![
            range(ResourceType::Srv, 0, 8, 0, 0),
            range(ResourceType::Uav, 8, 4, 0, 0),
            range(ResourceType::Sampler, 0, 4, 1, 2),
        ],
        io: StageIo::Cs(ComputeIo {
            rsrc2: 3 << 1,
            threads: [1, 1, 1],
        }),
        code: words.into_iter().flat_map(u32::to_le_bytes).collect(),
    };
    let (shader, _) = build_compute_shader(&native).unwrap();
    // Two cubes of one level, slice-major: cube 0 all 10; cube 1 +X 20, the rest 30.
    let texels: Vec<_> = (0..12)
        .flat_map(|face| {
            let v = match face {
                0..=5 => 10.0,
                6 => 20.0,
                _ => 30.0,
            };
            std::iter::repeat_n([v; 4], SIZE * SIZE)
        })
        .collect();
    let sampler = D3D12_SAMPLER_DESC {
        Filter: D3D12_FILTER_MIN_MAG_MIP_POINT,
        AddressU: D3D12_TEXTURE_ADDRESS_MODE_CLAMP,
        AddressV: D3D12_TEXTURE_ADDRESS_MODE_CLAMP,
        AddressW: D3D12_TEXTURE_ADDRESS_MODE_CLAMP,
        MaxLOD: f32::MAX,
        MaxAnisotropy: 1,
        ..Default::default()
    };
    for (name, warp) in [("WARP", true), ("hardware", false)] {
        let Ok(host) = Host::new(warp) else {
            eprintln!("no SM 6.6 {name} device; skipped");
            continue;
        };
        let (root, pso) = host.compute_pipeline(&shader).unwrap();
        let out = host
            .dispatch(
                &root,
                &pso,
                &Dispatch {
                    roots: vec![(
                        0,
                        Root::Constants(vec![0; shader.user_data_dwords() as usize]),
                    )],
                    views: &[
                        View::Cube(SIZE as u32, 1, &texels),
                        View::RawUav(faces.len() as u32),
                    ],
                    samplers: &[sampler],
                    groups: [1, 1, 1],
                },
            )
            .unwrap();
        for (i, &(face, want)) in faces.iter().enumerate() {
            assert_eq!(
                f32::from_bits(out[0][i]),
                want,
                "{name}: face operand {face}"
            );
        }
    }
}
