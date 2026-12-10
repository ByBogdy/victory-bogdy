//! VIctory Bogdy V2.0: the NVIDIA opaque-ray build of the ray-tracing
//! replacements (`opaque_rays.rs`, compiled by `build.rs`): every query it
//! changes, it changes in both places, and none that culls by opacity.

#[path = "../opaque_rays.rs"]
mod opaque_rays;

use opaque_rays::{opaque_variant, OPAQUE_RAY_PROGRAMS};

fn source(hash: &str) -> String {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../shaders/replace")
        .join(format!("{hash}.compute.hlsl"));
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// The queries of each program traced opaque: all but the contact queries
/// that already cull non-opaque geometry (one in `afeea48bbb9913ad` and one
/// in `e8c962358d862e3f`), as in the build verified on an RTX 4080.
const OPAQUE_QUERIES: [(&str, usize); 11] = [
    ("17829ac71aab4e8d", 2),
    ("3592426e3e9142d8", 8),
    ("36f04a4ed0ad1d9b", 4),
    ("41d9434155880e8a", 3),
    ("6d7fe7745ab9c6d8", 7),
    ("9ac4b1d124bf5473", 3),
    ("a1b20bc47e3c9597", 4),
    ("afeea48bbb9913ad", 2),
    ("b58eb3ca6ee46427", 8),
    ("e8c962358d862e3f", 4),
    ("f22a76fcb967ee59", 5),
];

#[test]
fn should_trace_every_query_opaque_except_those_culling_by_opacity() {
    for (hash, want) in OPAQUE_QUERIES {
        assert!(OPAQUE_RAY_PROGRAMS.contains(&hash));
        let src = source(hash);
        let out = opaque_variant(&src).expect(hash);
        let templates = out.matches("RayQuery<OPAQUE_RAYS(").count();
        let forced = out.matches("force_opaque(").count() - 1; // its definition
        assert_eq!(templates, want, "{hash}: templates");
        assert_eq!(forced, want, "{hash}: calls");
        // Nothing else of the source changes.
        let body = out.split_once("uint force_opaque(uint f) { return OPAQUE_RAYS(f); }\n").expect("prelude").1;
        let mut back = body.to_owned();
        for wrapped in ["OPAQUE_RAYS(", "force_opaque("] {
            while let Some(at) = back.find(wrapped) {
                // Drop the wrapper and its closing parenthesis.
                let open = at + wrapped.len();
                let mut depth = 0;
                let close = back[open..]
                    .char_indices()
                    .find_map(|(i, c)| match c {
                        '(' => {
                            depth += 1;
                            None
                        }
                        ')' if depth == 0 => Some(open + i),
                        ')' => {
                            depth -= 1;
                            None
                        }
                        _ => None,
                    })
                    .expect("closed");
                back.replace_range(close..=close, "");
                back.replace_range(at..open, "");
            }
        }
        assert_eq!(back, src, "{hash}");
    }
}

#[test]
fn should_leave_a_query_culling_non_opaque_geometry_as_it_is() {
    let src = "RayQuery<RAY_FLAG_ACCEPT_FIRST_HIT_AND_END_SEARCH | RAY_FLAG_CULL_NON_OPAQUE> q;\n\
               q.TraceRayInline(s, RAY_FLAG_CULL_NON_OPAQUE, 0x10u, r);\n\
               RayQuery<RAY_FLAG_FORCE_NON_OPAQUE> p;\n\
               p.TraceRayInline(s, 2u, 88u, r);\n\
               RayQuery<RAY_FLAG_NONE> n;\n\
               n.TraceRayInline(s, 0x84, 255u, r);\n\
               RayQuery<RAY_FLAG_NONE> m;\n\
               m.TraceRayInline(s, flags_1089, 255u, r);\n";
    let out = opaque_variant(src).unwrap();
    assert!(out.contains("RayQuery<RAY_FLAG_ACCEPT_FIRST_HIT_AND_END_SEARCH | RAY_FLAG_CULL_NON_OPAQUE> q;"));
    assert!(out.contains("q.TraceRayInline(s, RAY_FLAG_CULL_NON_OPAQUE, 0x10u, r);"));
    assert!(out.contains("RayQuery<OPAQUE_RAYS(RAY_FLAG_FORCE_NON_OPAQUE)> p;"));
    assert!(out.contains("p.TraceRayInline(s, force_opaque(2u), 88u, r);"));
    assert!(out.contains("RayQuery<RAY_FLAG_NONE> n;"));
    assert!(out.contains("n.TraceRayInline(s, 0x84, 255u, r);"));
    assert!(out.contains("m.TraceRayInline(s, force_opaque(flags_1089), 255u, r);"));
}

#[test]
fn should_change_nothing_without_a_ray_query() {
    assert_eq!(opaque_variant("void main() {}"), None);
}
