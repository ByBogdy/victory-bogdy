//! Translated shaders kept on disk (decision 0003): under the configured
//! cache folder, keyed by the container's content and by the translator
//! (the BLAKE3 of its sources) and its settings, so a changed translator
//! never serves an old translation. Entries go through
//! `victory-pipeline`'s content-addressed cache, which writes them
//! atomically; an entry that does not read back is translated again.
//!
//! The entry is our own encoding of [`HostShader`]: a field added to it
//! must be added to `encode` and `decode` too (entries of older builds
//! are ignored anyway).

use std::path::PathBuf;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use victory_pipeline::{Cache, Converter};
use victory_shader::emit::{HostShader, StaticSampler, UserData};
use victory_shader::resource::RootIndexedView;
use victory_shader::{HwStage, RootType};

static CACHE: OnceLock<Cache> = OnceLock::new();
static HITS: AtomicU64 = AtomicU64::new(0);
static MISSES: AtomicU64 = AtomicU64::new(0);

/// Keeps translated shaders in `dir` from now on.
pub fn use_shader_cache(dir: PathBuf) {
    #[cfg(windows)]
    crate::pipeline::samplers::use_folder(dir.with_file_name("pipelines"));
    match Cache::open(dir) {
        Ok(cache) => {
            let _ = CACHE.set(cache);
        }
        Err(e) => tracing::warn!(error = %e, "no shader cache"),
    }
}

/// Shaders found in the cache and translated since the start.
pub(crate) fn counts() -> (u64, u64) {
    (HITS.load(Ordering::Relaxed), MISSES.load(Ordering::Relaxed))
}

/// What identifies a translation beside its container: the translator
/// (the BLAKE3 of its sources, `build.rs`), the settings it runs with, and
/// what it was told of the host. Not our executable: a rebuild of anything
/// else used to translate every shader again.
fn build() -> [u8; 32] {
    // The view heap's null slot differs by host GPU: a translation cached
    // without the clamp must not be served (`host_settings` below).
    crate::descriptor::host::probe_view_limit();
    static FIXED: OnceLock<Vec<u8>> = OnceLock::new();
    let fixed = FIXED.get_or_init(|| {
        let limit = victory_shader::emit::loop_limit();
        if limit != victory_shader::emit::DEFAULT_LOOP_LIMIT {
            tracing::warn!(
                limit,
                "VICTORY_SHADER_LOOP_LIMIT: translated loops stop sooner"
            );
        }
        let mut bytes = env!("VICTORY_TRANSLATOR").as_bytes().to_vec();
        bytes.extend_from_slice(&limit.to_le_bytes());
        // Which group barriers wait is part of the translation too.
        bytes.push(victory_shader::emit::group_sync());
        // So are the switches that pick the form of a wave64 program:
        // without them here a run with `VICTORY_WAVE_WIDE=0` was
        // served the translations an earlier run of the same
        // executable had cached with the switch unset.
        for name in [
            "VICTORY_WAVE_WIDE",
            "VICTORY_WAVE_DEEP_SKIPS",
            "VICTORY_WAVE_OWN_BITS",
            "VICTORY_WAVE_LOCAL",
            "VICTORY_F16_NEAREST",
            "VICTORY_FILTER_3D",
            "VICTORY_HELPER_OWN",
            "VICTORY_FIRSTLANE_OWN",
            "VICTORY_FIRST_HALF",
            "VICTORY_STRICT_JOINS",
            "VICTORY_MESH_OUTPUT_STRICT",
            "VICTORY_BVH_FENCES",
            "VICTORY_BVH_BOUNDS",
            // ReVIctory d6b7c52d (`emit::bvh_page_reuse`).
            "VICTORY_BVH_PAGE_REUSE",
            // VIctory-NVIDIA #3067 (`bvh::inverted_miss`).
            "VICTORY_BVH_INVERTED_MISS",
            // VIctory-NVIDIA #2993 (`emit::loaded_joins_data`).
            "VICTORY_LOADED_JOINS_DATA",
            "VICTORY_BVH_FAULT_SITES",
            "VICTORY_THREAD_TICKET",
            "VICTORY_LDS_LOOP_ATOMICS",
            "VICTORY_LDS_BOUNDS",
            // beta12 team d's translator ports (`victory_shader::emit`).
            "VICTORY_CVT_RPI_EXACT",
            "VICTORY_SAMPLE_Z_OFFSET",
            "VICTORY_GATHER_L_ARRAYS",
            "VICTORY_GATHER_L_BORDER",
            "VICTORY_COMPUTE_LOD",
            "VICTORY_CUBE_ARRAYS",
            // VIctory-NVIDIA #3844 (`emit::loop_trips`).
            "VICTORY_LOOP_TRIPS",
            // VIctory-NVIDIA #3894 (`emit::vmem_align4`).
            "VICTORY_VMEM_ALIGN4",
            // VIctory-NVIDIA #2462 (`emit::class_bitwise`).
            "VICTORY_CLASS_BITWISE",
            // VIctory-NVIDIA #2421 (`emit::uav_order_wave64`).
            "VICTORY_UAV_ORDER",
            // VIctory-NVIDIA #2479 (`emit::mesh_stride_xyz`).
            "VICTORY_MESH_STRIDE_XYZ",
            // VIctory-NVIDIA #2487 (`emit::scc_carry`).
            "VICTORY_SCC_CARRY",
            // VIctory-NVIDIA #1809 (`emit::heap_view_addresses`).
            "VICTORY_HEAP_VIEW_ADDRESSES",
            // VIctory-NVIDIA #4003 (`emit::packed_store`).
            "VICTORY_PACKED_STORE",
            // foxhound #213 / VIctory-NVIDIA #2387 (`emit::mac_acc_mods`).
            "VICTORY_MAC_ACC_MODS",
            // VIctory-NVIDIA #4595 (`emit::lds_neg_cas`).
            "VICTORY_LDS_NEG_CAS",
            // Marvisak/VIctory #3917 (`emit::lane_mask`).
            "VICTORY_LANE_MASK",
            // Marvisak/VIctory #3918 (`emit::stencil_gather`).
            "VICTORY_STENCIL_GATHER",
            // foxhound #70 / VIctory-NVIDIA #888 (`emit::loop_guard`).
            "VICTORY_LOOP_GUARD",
            // foxhound #104 (`emit::fssm_plain`).
            "VICTORY_FSSM_PLAIN",
        ] {
            bytes.extend_from_slice(name.as_bytes());
            bytes.push(b'=');
            if let Some(value) = std::env::var_os(name) {
                bytes.extend_from_slice(value.as_encoded_bytes());
            }
            bytes.push(0);
        }
        // Switches the translator read that were not keyed before
        // (`VICTORY_LDS_FIRST_INIT`, `VICTORY_LOOPS_WAVE`,
        // `VICTORY_RDNA_FLOAT`): only while set, so that the translations
        // cached without them keep their key.
        for name in [
            "VICTORY_LDS_FIRST_INIT",
            "VICTORY_LOOPS_WAVE",
            "VICTORY_RDNA_FLOAT",
            // beta17 picture ports (`emit::legacy_mad_flush`, `cvt_saturate`,
            // `lshl_add_scc`, `div_fixup_zero_first`): opt-in, keyed only
            // while set, so beta16's translations and the driver's cache of
            // them stay valid.
            "VICTORY_LEGACY_MAD_FLUSH",
            "VICTORY_CVT_SATURATE",
            "VICTORY_LSHL_ADD_SCC",
            "VICTORY_DIV_FIXUP_ZERO_FIRST",
        ] {
            if let Some(value) = std::env::var_os(name) {
                bytes.extend_from_slice(name.as_bytes());
                bytes.push(b'=');
                bytes.extend_from_slice(value.as_encoded_bytes());
                bytes.push(0);
            }
        }
        // So is whether accesses by title address across a 64 KiB page are
        // counted or take each dword from its own (`VICTORY_SEAM_LOADS`):
        // only while it is set, as the early depth test below.
        let seams = victory_shader::emit::seam_loads();
        if seams != victory_shader::emit::Seams::Off {
            tracing::info!(?seams, "VICTORY_SEAM_LOADS: accesses by title address across a 64 KiB page are counted, or (On) take each dword from its own page");
            bytes.extend_from_slice(format!("VICTORY_SEAM_LOADS={seams:?}").as_bytes());
            bytes.push(0);
        }
        // So is whether pixel programs keep the console's early depth test
        // (`VICTORY_EARLY_DEPTH=1`): only while it is on, so that the
        // translations cached without it are still served without it.
        if victory_shader::emit::early_depth() {
            tracing::info!(
                "VICTORY_EARLY_DEPTH=1: pixel programs whose console code tests depth before them get the host's early depth-stencil test"
            );
            bytes.extend_from_slice(b"VICTORY_EARLY_DEPTH=1");
            bytes.push(0);
        }
        // So is whether the structure builder's memory views are coherent
        // only where it asks (`VICTORY_BVH_COHERENT_GLC`), only when on
        // (trustno1-coder/VIctory-NVIDIA #3063).
        if victory_shader::emit::builder_coherent_glc() {
            tracing::info!(
                "VICTORY_BVH_COHERENT_GLC=1: the structure builder's memory views are coherent only where it asks"
            );
            bytes.extend_from_slice(b"VICTORY_BVH_COHERENT_GLC=1");
            bytes.push(0);
        }
        // From eikkapine/victory-amd PR #39: `VICTORY_MEMORY_PEEL` (1 or 2)
        // and `VICTORY_MEMORY_UINT4=1` change loads by address. Only when
        // on, so translations cached without them keep their key.
        match victory_shader::emit::memory_peel() {
            0 => {}
            level => {
                bytes.extend_from_slice(format!("VICTORY_MEMORY_PEEL={level}").as_bytes());
                bytes.push(0);
            }
        }
        if victory_shader::emit::memory_uint4() {
            bytes.extend_from_slice(b"VICTORY_MEMORY_UINT4=1");
            bytes.push(0);
        }
        // (Programs with loop limits of their own are keyed apart:
        // `host_shader`.)
        if !program_loop_limits().is_empty() {
            tracing::info!(
                programs = ?program_loop_limits(),
                "VICTORY_SHADER_LOOP_LIMIT_OF: these programs' loops stop sooner"
            );
        }
        // And which clean-up passes ran over the translated code.
        bytes.extend_from_slice(&victory_shader::emit::shader_opt().to_le_bytes());
        bytes
    });
    let mut hash = blake3::Hasher::new();
    hash.update(fixed);
    for value in victory_shader::emit::host_settings() {
        hash.update(&value.to_le_bytes());
    }
    *hash.finalize().as_bytes()
}

/// Loop limits of single programs (`VICTORY_SHADER_LOOP_LIMIT_OF=<hash>:<limit>,...`):
/// the 16 hex digits a run's log names a shader by (the start of the BLAKE3
/// hash of its container), and the limit of that program's loops in place of
/// its stage's. From trustno1-coder/VIctory-NVIDIA #3063: the title's BVH
/// rehydration programs (`caa78b8ca62bc3d6` Box16Rehydration,
/// `28918b7150a7aad5` Box32Rehydration) go round a node's children as many
/// times as the top byte of its header says, and the lanes past a
/// structure's last node read that byte from whatever lies after it, up to
/// 255 times; a real node has at most 4 children, their other loops at most
/// 24 rounds. A recorded loading frame there: the two programs 200 ms -> 32
/// ms with a limit of 32, the same picture.
fn program_loop_limits() -> &'static [(String, u32)] {
    static LIMITS: OnceLock<Vec<(String, u32)>> = OnceLock::new();
    LIMITS.get_or_init(|| {
        parse_program_loop_limits(
            std::env::var("VICTORY_SHADER_LOOP_LIMIT_OF")
                .ok()
                .as_deref(),
        )
    })
}

/// The loop limit of its own `VICTORY_SHADER_LOOP_LIMIT_OF` names for the
/// program in `container`.
fn program_loop_limit(container: &[u8]) -> Option<u32> {
    program_loop_limit_in(program_loop_limits(), container)
}

/// `VICTORY_SHADER_LOOP_LIMIT_OF`'s value: entries that are not a hash of 16
/// hex digits and a limit (decimal or `0x` hex) of at least 1 are left out.
fn parse_program_loop_limits(value: Option<&str>) -> Vec<(String, u32)> {
    value
        .unwrap_or("")
        .split(',')
        .filter_map(|entry| {
            let (hash, limit) = entry.split_once(':')?;
            let hash = hash.trim().to_ascii_lowercase();
            let limit = limit.trim();
            let limit = match limit.strip_prefix("0x") {
                Some(hex) => u32::from_str_radix(hex, 16).ok(),
                None => limit.parse().ok(),
            }?;
            (hash.len() == 16 && hash.bytes().all(|b| b.is_ascii_hexdigit()) && limit > 0)
                .then_some((hash, limit))
        })
        .collect()
}

/// The limit `limits` names for `container` (hashed only when there are any).
fn program_loop_limit_in(limits: &[(String, u32)], container: &[u8]) -> Option<u32> {
    if limits.is_empty() {
        return None;
    }
    let hash = blake3::hash(container).to_hex();
    limits
        .iter()
        .find(|(h, _)| h.as_str() == &hash[..16])
        .map(|&(_, limit)| limit)
}

/// What tells one set of translations from another ([`build`]).
pub(crate) fn translation() -> [u8; 32] {
    build()
}

/// Puts the translation of `container` into the cache before any title asks
/// for it (`victory shaders`): whether it was there already, or why it does
/// not translate. The host is opened first, as a run does: what the card
/// can do decides the form of some programs.
pub fn precompile(container: &[u8]) -> Result<bool, String> {
    let _ = crate::host::host();
    let misses = MISSES.load(Ordering::Relaxed);
    host_shader(container)?;
    // (Counts other threads' misses too: the caller only adds them up.)
    Ok(MISSES.load(Ordering::Relaxed) == misses)
}

/// The translation of a console shader container, from the cache when
/// there is one.
pub(crate) fn host_shader(container: &[u8]) -> Result<HostShader, String> {
    shader_variant(container, None)
}

/// From trustno1-coder/VIctory-NVIDIA 8fdfef0e (`VICTORY_MESH_LINK=1`): which
/// linked variant of a container [`linked_shader`] translates.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) enum MeshLink<'a> {
    /// A pixel program with its unread inputs removed.
    Pixel,
    /// A mesh program keeping only the outputs this linked pixel program
    /// (`None`: none, a depth-only draw) reads.
    Mesh(Option<&'a [u8]>),
}

/// A linked variant ([`MeshLink`]), cached under its own key: the build's
/// with the variant and the pixel program's code, so it never meets the
/// plain translation.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn linked_shader(container: &[u8], link: MeshLink<'_>) -> Result<HostShader, String> {
    shader_variant(container, Some(link))
}

/// The cache key of a translation: the build's, with the program's own loop
/// limit and the link variant when there are any.
fn variant_key(build: [u8; 32], limit: Option<u32>, link: Option<&MeshLink<'_>>) -> [u8; 32] {
    let mut key = match limit {
        Some(limit) => {
            let mut named = blake3::Hasher::new();
            named.update(&build);
            named.update(b"VICTORY_SHADER_LOOP_LIMIT_OF=");
            named.update(&limit.to_le_bytes());
            *named.finalize().as_bytes()
        }
        None => build,
    };
    if let Some(link) = link {
        let mut hasher = blake3::Hasher::new();
        hasher.update(&key);
        match link {
            MeshLink::Pixel => {
                hasher.update(b"linked pixel");
            }
            MeshLink::Mesh(pixel) => {
                hasher.update(b"linked mesh");
                if let Some(pixel) = pixel {
                    hasher.update(pixel);
                }
            }
        }
        key = *hasher.finalize().as_bytes();
    }
    key
}

fn shader_variant(container: &[u8], link: Option<MeshLink<'_>>) -> Result<HostShader, String> {
    use victory_shader::emit;
    // A program with a loop limit of its own (`VICTORY_SHADER_LOOP_LIMIT_OF`)
    // is translated with it and has its own key: the build's with the
    // limit; every other program keeps the one it had.
    let limit = program_loop_limit(container);
    let translate = |c: &[u8]| {
        // From trustno1-coder/VIctory-NVIDIA #2580 (c07ab7de): not in the
        // translations on disk, up to half a second here; what waits for the
        // pipeline this thread builds waits as for a compile.
        #[cfg(windows)]
        crate::pipeline::translation_begins();
        emit::with_program_loop_limit(limit, || match &link {
            None => emit::translate(c),
            Some(MeshLink::Pixel) => emit::link_pixel(c),
            Some(MeshLink::Mesh(pixel)) => emit::link_mesh(c, *pixel),
        })
        .map_err(|e| e.to_string())
    };
    let key = variant_key(build(), limit, link.as_ref());
    let shader = match CACHE.get() {
        Some(cache) => cached(cache, &key, container, translate),
        None => translate(container),
    }?;
    // Its static samplers into the list every process makes them from.
    #[cfg(windows)]
    crate::pipeline::samplers::know(&shader.static_samplers);
    Ok(shader)
}

/// The cache entry's converter: the build and the container in, the
/// encoded translation out. `ran` tells a miss from a hit.
struct Translate<F> {
    translate: F,
    ran: AtomicBool,
}

impl<F: Fn(&[u8]) -> Result<HostShader, String> + Send + Sync> Converter for Translate<F> {
    fn id(&self) -> &'static str {
        "shader.dxil"
    }
    fn version(&self) -> u32 {
        // The build fingerprint in the input does the versioning.
        1
    }
    fn convert(&self, input: &[u8]) -> anyhow::Result<Vec<u8>> {
        self.ran.store(true, Ordering::Relaxed);
        let shader = (self.translate)(&input[32..]).map_err(anyhow::Error::msg)?;
        Ok(encode(&shader))
    }
}

fn cached(
    cache: &Cache,
    build: &[u8; 32],
    container: &[u8],
    translate: impl Fn(&[u8]) -> Result<HostShader, String> + Send + Sync,
) -> Result<HostShader, String> {
    let input = [&build[..], container].concat();
    let converter = Translate {
        translate,
        ran: AtomicBool::new(false),
    };
    for _ in 0..2 {
        let path = cache
            .get_or_convert(&converter, &input)
            .map_err(|e| format!("{e:#}"))?;
        if let Some(shader) = std::fs::read(&path).ok().and_then(|b| decode(&b)) {
            let (counter, what) = if converter.ran.load(Ordering::Relaxed) {
                (&MISSES, "translated and cached")
            } else {
                (&HITS, "from the cache")
            };
            counter.fetch_add(1, Ordering::Relaxed);
            tracing::debug!(path = %path.display(), "shader {what}");
            return Ok(shader);
        }
        tracing::debug!(path = %path.display(), "unreadable shader cache entry; translating again");
        let _ = std::fs::remove_file(&path);
    }
    MISSES.fetch_add(1, Ordering::Relaxed);
    (converter.translate)(container)
}

const MAGIC: &[u8; 4] = b"VSH1";
const STAGES: [HwStage; 8] = [
    HwStage::Ls,
    HwStage::Hs,
    HwStage::Es,
    HwStage::Gs,
    HwStage::Vs,
    HwStage::Ps,
    HwStage::Ms,
    HwStage::Cs,
];

fn root_code(r: RootType) -> u32 {
    match r {
        RootType::Constants => 0,
        RootType::Descriptor => 1,
        RootType::Table => 2,
        RootType::ImmediateSampler => 3,
        RootType::ResourceHeap => 4,
        RootType::SamplerHeap => 5,
        RootType::Other(x) => 6 + x,
    }
}

fn root_type(code: u32) -> RootType {
    match code {
        0 => RootType::Constants,
        1 => RootType::Descriptor,
        2 => RootType::Table,
        3 => RootType::ImmediateSampler,
        4 => RootType::ResourceHeap,
        5 => RootType::SamplerHeap,
        x => RootType::Other(x - 6),
    }
}

/// Little-endian words and length-prefixed lists.
fn encode(s: &HostShader) -> Vec<u8> {
    let mut out = MAGIC.to_vec();
    let word = |out: &mut Vec<u8>, v: u32| out.extend(v.to_le_bytes());
    let stage = STAGES.iter().position(|&x| x == s.stage).unwrap_or(0) as u32;
    word(&mut out, stage);
    word(&mut out, s.dxil.len() as u32);
    out.extend(&s.dxil);
    word(&mut out, s.user_data.len() as u32);
    for u in &s.user_data {
        for v in [u.index, u32::from(u.slot), root_code(u.root), u.dword] {
            word(&mut out, v);
        }
    }
    word(&mut out, s.samplers.len() as u32);
    for sampler in &s.samplers {
        for &v in sampler {
            word(&mut out, v);
        }
    }
    word(&mut out, s.static_samplers.len() as u32);
    for t in &s.static_samplers {
        let [u, v, w] = t.address;
        let words = [
            t.filter,
            u,
            v,
            w,
            t.mip_lod_bias.to_bits(),
            t.max_anisotropy,
            t.comparison,
            t.border,
            t.min_lod.to_bits(),
            t.max_lod.to_bits(),
        ];
        for v in words {
            word(&mut out, v);
        }
    }
    for slots in [&s.root_cbvs, &s.root_srvs, &s.root_uavs] {
        word(&mut out, slots.len() as u32);
        out.extend(slots);
    }
    word(&mut out, s.root_indexed_views.len() as u32);
    for view in &s.root_indexed_views {
        for value in [
            u32::from(view.table_slot),
            u32::from(view.constant_slot),
            view.constant_dword,
            view.byte_offset,
            u32::from(view.shift),
        ] {
            word(&mut out, value);
        }
    }
    out
}

fn decode(bytes: &[u8]) -> Option<HostShader> {
    struct Reader<'a>(&'a [u8]);
    impl<'a> Reader<'a> {
        fn take(&mut self, n: usize) -> Option<&'a [u8]> {
            let (head, rest) = self.0.split_at_checked(n)?;
            self.0 = rest;
            Some(head)
        }
        fn word(&mut self) -> Option<u32> {
            Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?))
        }
        fn list(&mut self) -> Option<Vec<u8>> {
            let n = self.word()? as usize;
            Some(self.take(n)?.to_vec())
        }
    }
    let mut r = Reader(bytes);
    if r.take(4)? != MAGIC {
        return None;
    }
    let stage = *STAGES.get(r.word()? as usize)?;
    let dxil = r.list()?;
    let n = r.word()? as usize;
    let mut user_data = Vec::with_capacity(n.min(256));
    for _ in 0..n {
        user_data.push(UserData {
            index: r.word()?,
            slot: u8::try_from(r.word()?).ok()?,
            root: root_type(r.word()?),
            dword: r.word()?,
        });
    }
    let n = r.word()? as usize;
    let mut samplers = Vec::with_capacity(n.min(256));
    for _ in 0..n {
        samplers.push([r.word()?, r.word()?, r.word()?, r.word()?]);
    }
    let n = r.word()? as usize;
    let mut static_samplers = Vec::with_capacity(n.min(256));
    for _ in 0..n {
        static_samplers.push(StaticSampler {
            filter: r.word()?,
            address: [r.word()?, r.word()?, r.word()?],
            mip_lod_bias: f32::from_bits(r.word()?),
            max_anisotropy: r.word()?,
            comparison: r.word()?,
            border: r.word()?,
            min_lod: f32::from_bits(r.word()?),
            max_lod: f32::from_bits(r.word()?),
        });
    }
    let root_cbvs = r.list()?;
    let root_srvs = r.list()?;
    let root_uavs = r.list()?;
    let n = r.word()? as usize;
    let mut root_indexed_views = Vec::with_capacity(n.min(256));
    for _ in 0..n {
        root_indexed_views.push(RootIndexedView {
            table_slot: u8::try_from(r.word()?).ok()?,
            constant_slot: u8::try_from(r.word()?).ok()?,
            constant_dword: r.word()?,
            byte_offset: r.word()?,
            shift: u8::try_from(r.word()?).ok().filter(|&s| s < 32)?,
        });
    }
    r.0.is_empty().then_some(HostShader {
        stage,
        dxil,
        user_data,
        samplers,
        static_samplers,
        root_cbvs,
        root_srvs,
        root_uavs,
        root_indexed_views,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 8fdfef0e: linked variants never share the plain translation's key,
    /// and a mesh linked to another pixel program gets another key.
    #[test]
    fn mesh_link_variants_have_their_own_keys() {
        let build = [7u8; 32];
        let plain = variant_key(build, None, None);
        assert_eq!(plain, build);
        let pixel = variant_key(build, None, Some(&MeshLink::Pixel));
        let alone = variant_key(build, None, Some(&MeshLink::Mesh(None)));
        let a = variant_key(build, None, Some(&MeshLink::Mesh(Some(b"a"))));
        let b = variant_key(build, None, Some(&MeshLink::Mesh(Some(b"b"))));
        let limited = variant_key(build, Some(64), Some(&MeshLink::Pixel));
        let keys = [plain, pixel, alone, a, b, limited];
        for (i, x) in keys.iter().enumerate() {
            for y in &keys[i + 1..] {
                assert_ne!(x, y);
            }
        }
    }

    fn shader() -> HostShader {
        HostShader {
            stage: HwStage::Ps,
            dxil: b"DXBC and the rest".to_vec(),
            user_data: vec![UserData {
                index: 8,
                slot: 1,
                root: RootType::Table,
                dword: 0,
            }],
            samplers: vec![[0x400, 0xc0_0000, 0x18f0_0000, 0]],
            static_samplers: vec![StaticSampler::from_words([
                0x400,
                0xc0_0000,
                0x18f0_0000,
                0,
            ])],
            root_cbvs: vec![2],
            root_srvs: vec![0, 3],
            root_uavs: vec![1],
            root_indexed_views: vec![RootIndexedView {
                table_slot: 1,
                constant_slot: 2,
                constant_dword: 3,
                byte_offset: 32,
                shift: 5,
            }],
        }
    }

    #[test]
    fn programs_named_with_a_loop_limit_are_found_by_the_hash_of_their_container() {
        use super::{parse_program_loop_limits, program_loop_limit_in};
        // VIctory-NVIDIA #3063's test.
        let a = blake3::hash(b"one container").to_hex()[..16].to_owned();
        let b = blake3::hash(b"another").to_hex()[..16].to_owned();
        let limits =
            parse_program_loop_limits(Some(&format!(" {}:32, {b}:0x20,", a.to_uppercase())));
        assert_eq!(limits, [(a.clone(), 32), (b, 32)]);
        assert_eq!(program_loop_limit_in(&limits, b"one container"), Some(32));
        assert_eq!(program_loop_limit_in(&limits, b"another"), Some(32));
        assert_eq!(program_loop_limit_in(&limits, b"not named"), None);
        assert_eq!(program_loop_limit_in(&[], b"one container"), None);
        // A hash that is not 16 hex digits, a limit of 0 or none, no colon.
        for bad in [
            format!("{}:32", &a[..15]),
            format!("{a}z:32"),
            format!("{a}:0"),
            format!("{a}:"),
            a.clone(),
        ] {
            assert_eq!(parse_program_loop_limits(Some(&bad)), [], "{bad:?}");
        }
        assert_eq!(parse_program_loop_limits(None), []);
    }

    #[test]
    fn translations_come_back_from_the_cache() {
        let dir = tempfile::tempdir().unwrap();
        let cache = Cache::open(dir.path()).unwrap();
        let build = [7u8; 32];
        let container = b"a console container".as_slice();
        let runs = AtomicU64::new(0);
        let translate = |_: &[u8]| {
            runs.fetch_add(1, Ordering::Relaxed);
            Ok(shader())
        };
        assert_eq!(cached(&cache, &build, container, translate), Ok(shader()));
        assert_eq!(cached(&cache, &build, container, translate), Ok(shader()));
        assert_eq!(runs.load(Ordering::Relaxed), 1, "the second came from disk");

        // Another build translates again.
        assert_eq!(cached(&cache, &[8; 32], container, translate), Ok(shader()));
        assert_eq!(runs.load(Ordering::Relaxed), 2);

        // A damaged entry is a miss, translated and stored again.
        for e in walk(dir.path()) {
            std::fs::write(e, b"VSH1 broken").unwrap();
        }
        assert_eq!(cached(&cache, &build, container, translate), Ok(shader()));
        assert_eq!(runs.load(Ordering::Relaxed), 3);
        assert_eq!(cached(&cache, &build, container, translate), Ok(shader()));
        assert_eq!(runs.load(Ordering::Relaxed), 3);

        // Failures are not stored.
        let fail = |_: &[u8]| Err::<HostShader, _>("unsupported".to_owned());
        assert!(cached(&cache, &build, b"other", fail).is_err());
    }

    fn walk(dir: &std::path::Path) -> Vec<PathBuf> {
        let mut files = Vec::new();
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            if e.path().is_dir() {
                files.extend(walk(&e.path()));
            } else {
                files.push(e.path());
            }
        }
        files
    }

    #[test]
    fn entries_round_trip_and_reject_damage() {
        let bytes = encode(&shader());
        assert_eq!(decode(&bytes), Some(shader()));
        assert_eq!(decode(&bytes[..bytes.len() - 1]), None);
        assert_eq!(decode(&[bytes.as_slice(), &[0]].concat()), None);
        assert_eq!(decode(b"VSH0"), None);
    }
}
