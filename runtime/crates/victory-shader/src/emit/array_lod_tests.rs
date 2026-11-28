//! Synthetic pixel-shader regression for the DXIL CalculateLOD contract.
use super::{HostShader, container, emit, validator};
use crate::dxbc::{Container, FourCC};
use crate::native::{
    HwStage, NativeProgram, ResourceType, RootParam, RootType, StageIo, UsedResource,
};
use crate::{io, ir, resource, structure};

fn array_lod(dimension: u32) -> HostShader {
    let mut words = vec![
        0xBE81_0380,
        0xBE83_0380,
        0xF40C_0400,
        0xFA00_0000, // texture from table s0 into s16..23
        0xF408_0601,
        0xFA00_0000, // sampler from table s2 into s24..27
    ];
    for (reg, value) in [0.25f32, 0.5, 31.0].into_iter().enumerate() {
        words.extend([0x7E00_02FF | ((reg as u32) << 17), value.to_bits()]);
    }
    // image_get_lod, dmask:RG, texture s16, sampler s24, result v10..11.
    words.extend([0xF000_0300 | (0x60 << 18) | (dimension << 3), 0x00C4_0A00]);
    words.extend([0xF800_1803, 0x0000_0B0A, 0xBF81_0000]); // export RG; end
    let table = |user_data, slot| RootParam {
        root: RootType::Table,
        table_offset_dwords: 0,
        sgprs: 1,
        base_register: 0,
        user_data,
        slot,
    };
    let range = |kind, user_data, slot, dwords| UsedResource {
        kind,
        root: RootType::Table,
        table_offset_dwords: 0,
        lower_bound: 0,
        stride: 0,
        dwords,
        user_data,
        slot,
    };
    let native = NativeProgram {
        stage: HwStage::Ps,
        wave64: false,
        vgprs: 16,
        layout: vec![table(0, 0), table(2, 1)],
        used: vec![
            range(ResourceType::Srv, 0, 0, 8),
            range(ResourceType::Sampler, 2, 1, 4),
        ],
        io: StageIo::Ps {
            inputs: vec![],
            input_addr: 0,
            db_shader_control: 0,
            patches: vec![],
        },
        code: words.into_iter().flat_map(u32::to_le_bytes).collect(),
    };
    let target = container::SigElement {
        name: "SV_Target".into(),
        index: 0,
        kind: 16,
        comp: 9,
        interp: 0,
        row: Some(0),
        col: 0,
        cols: 2,
        usage: 3,
        half: false,
    };
    let isg = container::signature(&[], true);
    let osg = container::signature(&[target], false);
    let bytes = crate::dxbc::build(&[(FourCC::ISG1, &isg), (FourCC::OSG1, &osg)]);
    let container = Container::parse(&bytes).unwrap();
    let p = ir::build(&native.code, false, native.vgprs).unwrap();
    let st = structure::structure(&p).unwrap();
    let res = resource::track(&p, &native.layout, native.stage, Some(&st)).unwrap();
    let io = io::raise(&p, &native).unwrap();
    emit(&container, &native, &p, &st, &io, &res).expect("synthetic pixel program lowers")
}

#[test]
#[ignore = "explicit native DXIL validator required; never silently skipped"]
fn array_lod_unused_coordinates_pass_native_dxil_validation() {
    let mut validator = validator::Validator::load(validator::Validator::default_path().as_deref())
        .expect("native DXIL validator required");
    for (dimension, name) in [
        (4, "1DArray"),
        (5, "2DArray"),
        (0, "1D"),
        (1, "2D"),
        (2, "3D"),
    ] {
        let mut shader = array_lod(dimension);
        validator
            .validate(&mut shader.dxil)
            .unwrap_or_else(|e| panic!("{name}: {e}"));
    }
}
