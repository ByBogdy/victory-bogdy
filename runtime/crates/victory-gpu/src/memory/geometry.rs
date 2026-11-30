//! Ray tracing on (the structure builder runs): the index and vertex buffers
//! the builder's leaf-unpacking stage reads are made ready before its
//! dispatch (`VICTORY_BVH_GEOMETRY`).
//!
//! From FiveNine/victory-proton f7ace5b8 (2026-11-28): the stage that unpacks
//! a streamed structure's leaves (groups of 1,024 threads; its constants
//! three zeros, the count, the three axes' scales, 1) reads each triangle's
//! indices and corners from the title's own index and vertex buffers through
//! 48-byte geometry records, laid out as D3D12's triangles (transform, index
//! format, vertex format, index count, vertex count, index buffer, vertex
//! buffer, stride). No view names those buffers, so in the builder's first
//! frames most of their pages had no copy: the reads gave 0, the corners came
//! out at one point, and the unpacking is not done again. FiveNine's run on an
//! RX 9070 XT (Jason's house): leaves with real triangles 42 % -> 95 %, mostly
//! broken structures 498 -> 131; the rays no longer pass through walls (the
//! sky reflected indoors). The records are written by the title's CPU, so
//! they are read here, before the dispatch, and what they name is made ready.
//!
//! Switch (read once): `VICTORY_BVH_GEOMETRY=1` (off; nothing here is reached
//! without the builder). Opt-in, though on in FiveNine's tree: on
//! VIctory-NVIDIA issue #2109 an RX 9070 XT tester found that these pages
//! filled the arenas on long drives (~18 min, 62 arenas, 3,902 MB) until new
//! ray-tracing pages read zeros, and needed a reclaim of pages only this path
//! took. Here the pages count against the bound of pages held
//! (`VICTORY_BVH_HELD_MB`, 1,536 MB in `rt-lite`); pair it with
//! `VICTORY_BVH_RECLAIM_COLD=1` for long runs. Not measured on our card.
//!
//! Memory: each buffer at most [`BUFFER_MOST`], [`RECORDS_MOST`] records a
//! table, once per list and table.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

/// Bytes of a record.
const RECORD: usize = 48;
/// Records of one table read, at most.
const RECORDS_MOST: usize = 1024;
/// Records read at a time.
const CHUNK: usize = 32;
/// Bytes made ready of one buffer, at most (as `known`'s geometry bound).
const BUFFER_MOST: u64 = 16 << 20;
/// The format code of 32-bit indices (DXGI_FORMAT_R32_UINT); the title's own
/// 16-bit code (0x35) and any other read as 16-bit, as the program does.
const R32_UINT: u32 = 42;

/// Records whose buffers were made ready, tables read (for the line).
static STATS: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

/// `VICTORY_BVH_GEOMETRY` (see the module).
pub(super) fn on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let on = std::env::var_os("VICTORY_BVH_GEOMETRY").is_some_and(|v| v == "1");
        if on && super::builder_asked() {
            tracing::info!(
                on,
                "ray tracing: the index and vertex buffers the leaf-unpacking stage reads are made ready first \
                 (VICTORY_BVH_GEOMETRY; from FiveNine/victory-proton f7ace5b8)"
            );
        }
        on
    })
}

/// Whether a builder dispatch is the leaf-unpacking stage: groups of 1,024
/// threads, constants `[0, 0, 0, count, sx, sy, sz, 1, ..]`.
pub(super) fn is_unpack(threads: Option<[u32; 3]>, constants: &[u32]) -> bool {
    threads == Some([1024, 1, 1]) && matches!(*constants, [0, 0, 0, _, _, _, _, 1, ..])
}

/// A record's index buffer and its bytes (0, 0 without one) and vertex
/// buffer and its bytes; None for what is no record (past the last one).
fn parse(r: &[u8; RECORD]) -> Option<(u64, u64, u64, u64)> {
    let d = |at: usize| u32::from_le_bytes([r[at], r[at + 1], r[at + 2], r[at + 3]]);
    let q = |at: usize| u64::from(d(at)) | u64::from(d(at + 4)) << 32;
    let title = |a: u64| (1 << 32..1 << 40).contains(&a);
    let (index_format, indices, vertices) = (d(8), u64::from(d(16)), u64::from(d(20)));
    let (ib, vb, stride) = (q(24), q(32), q(40));
    let index_size = match (index_format, ib) {
        (_, 0) => 0,
        (R32_UINT, _) => 4,
        _ => 2,
    };
    if !title(vb)
        || !(4..=256).contains(&stride)
        || vertices == 0
        || vertices >= 1 << 24
        || indices >= 1 << 26
        || (index_size > 0 && (!title(ib) || indices == 0))
    {
        return None;
    }
    let vb_len = (vertices * stride).min(BUFFER_MOST);
    if index_size == 0 {
        return Some((0, 0, vb, vb_len));
    }
    Some((ib, (indices * index_size).min(BUFFER_MOST), vb, vb_len))
}

/// The records of the table at `table` in title memory, while they read as
/// records (through the kernel: the table is the title's and may be gone).
pub(super) fn records(table: u64) -> Vec<(u64, u64, u64, u64)> {
    let mut out = Vec::new();
    let mut bytes = [0u8; RECORD * CHUNK];
    'chunks: for first in (0..RECORDS_MOST).step_by(CHUNK) {
        bytes.fill(0);
        let Some(at) = table.checked_add((first * RECORD) as u64) else {
            break;
        };
        // (What is not there reads as zeros: no record.)
        let _ = crate::host::read_into(at as *const u8, &mut bytes);
        for r in bytes.chunks_exact(RECORD) {
            let Some(g) = <&[u8; RECORD]>::try_from(r).ok().and_then(parse) else {
                break 'chunks;
            };
            out.push(g);
        }
    }
    STATS[1].fetch_add(1, Relaxed);
    STATS[0].fetch_add(out.len() as u64, Relaxed);
    let tables = STATS[1].load(Relaxed);
    if tables == 1 || (tables.is_power_of_two() && tables >= 256) {
        tracing::info!(
            tables,
            records = STATS[0].load(Relaxed),
            "ray tracing: geometry tables of the leaf-unpacking stage read, and their records (VICTORY_BVH_GEOMETRY)"
        );
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(
        index_format: u32,
        indices: u32,
        vertices: u32,
        ib: u64,
        vb: u64,
        stride: u64,
    ) -> [u8; RECORD] {
        let mut r = [0u8; RECORD];
        r[8..12].copy_from_slice(&index_format.to_le_bytes());
        r[12..16].copy_from_slice(&6u32.to_le_bytes());
        r[16..20].copy_from_slice(&indices.to_le_bytes());
        r[20..24].copy_from_slice(&vertices.to_le_bytes());
        r[24..32].copy_from_slice(&ib.to_le_bytes());
        r[32..40].copy_from_slice(&vb.to_le_bytes());
        r[40..48].copy_from_slice(&stride.to_le_bytes());
        r
    }

    #[test]
    fn records_give_their_buffers() {
        // The title's 16-bit code.
        let r = record(0x35, 300, 100, 0x5_0000_0000, 0x6_0000_0000, 12);
        assert_eq!(parse(&r), Some((0x5_0000_0000, 600, 0x6_0000_0000, 1200)));
        let r = record(R32_UINT, 300, 100, 0x5_0000_0000, 0x6_0000_0000, 12);
        assert_eq!(parse(&r), Some((0x5_0000_0000, 1200, 0x6_0000_0000, 1200)));
        // Without indices.
        let r = record(0, 0, 99, 0, 0x6_0000_0000, 16);
        assert_eq!(parse(&r), Some((0, 0, 0x6_0000_0000, 99 * 16)));
        // Bounded.
        let r = record(0, 0, (1 << 24) - 1, 0, 0x6_0000_0000, 256);
        assert_eq!(parse(&r).map(|g| g.3), Some(BUFFER_MOST));
    }

    #[test]
    fn what_is_no_record_ends_the_table() {
        assert_eq!(parse(&[0; RECORD]), None);
        // Below 4 GiB, a stride that is none, an index buffer that is not
        // the title's, no vertices.
        assert_eq!(parse(&record(0, 0, 9, 0, 0x1000, 12)), None);
        assert_eq!(parse(&record(0, 0, 9, 0, 0x6_0000_0000, 2)), None);
        assert_eq!(parse(&record(0x35, 3, 9, 0x10, 0x6_0000_0000, 12)), None);
        assert_eq!(
            parse(&record(0x35, 0, 9, 0x5_0000_0000, 0x6_0000_0000, 12)),
            None
        );
        assert_eq!(parse(&record(0, 0, 0, 0, 0x6_0000_0000, 12)), None);
    }

    #[test]
    fn the_stage_is_known_by_its_groups_and_constants() {
        assert!(is_unpack(Some([1024, 1, 1]), &[0, 0, 0, 77, 1, 2, 3, 1]));
        assert!(is_unpack(Some([1024, 1, 1]), &[0, 0, 0, 77, 1, 2, 3, 1, 9]));
        assert!(!is_unpack(Some([64, 1, 1]), &[0, 0, 0, 77, 1, 2, 3, 1]));
        assert!(!is_unpack(Some([1024, 1, 1]), &[0, 0, 1, 77, 1, 2, 3, 1]));
        assert!(!is_unpack(Some([1024, 1, 1]), &[0, 0, 0, 77, 1, 2, 3]));
        assert!(!is_unpack(None, &[0, 0, 0, 77, 1, 2, 3, 1]));
    }
}
