//! BCPack: lossless packing of BC1-BC7 block streams, as the console's
//! DirectStorage hardware unpacks them. Decode only; BC2 is left out (no
//! title data uses it).
//!
//! A packed stream has no header. It is 12 or 16 interleaved rANS *lanes*;
//! each lane is a run of fragments (header byte, length, payload) coded with
//! one of 128 static models, and a fixed schedule decides which lane takes
//! the next input byte. The lanes' symbols form one record per block: two
//! back references (to one of the last 256 blocks, or to a per-format
//! dictionary that stands in for blocks -1 to -255) and the residuals of the
//! endpoints and indices against them. The models, the index rank tables,
//! the BC7 control codes and the dictionaries are constants of the format,
//! kept in `bcpack-tables.bin` beside this file ([`Tables::builtin`]).

use std::fmt;

#[cfg(target_arch = "x86_64")]
mod avx2;
#[cfg(target_arch = "x86_64")]
mod bc7_fast;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Error(pub &'static str);

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "BCPack: {}", self.0)
    }
}

impl std::error::Error for Error {}

const MODELS: usize = 128;
const BUCKETS: usize = 9;
const HISTORY: usize = 256;
const DICTIONARY: usize = 255;
/// rANS: decode while the state is above this, read while below.
const LOW: u32 = 1 << 24;
/// Input bytes per schedule round.
const ROUND_BYTES: usize = 8;

/// Bytes of the table file (see [`Tables::parse`]).
pub const TABLES_SIZE: usize = MODELS * BUCKETS * 2
    + 256
    + 64
    + 256
    + 64
    + 64
    + 512 * 2
    + DICTIONARY * (6 + 16 + 8 + 32 + 2 + 16 + 4 + 32 + 25 + 33 + 50 + 66);

/// Endpoints and indices of BC1, BC3, BC4 and BC5: small unsigned values,
/// summed per element modulo the element's width.
#[derive(Clone, Copy, Default)]
struct Plain {
    ep: [u8; 8],
    ix: [u8; 32],
}

#[derive(Clone, Copy, Default)]
struct Bc6Ep {
    /// Endpoint 0 R G B, then endpoints 1-3, left-aligned and biased.
    e: [[u16; 3]; 4],
}

#[derive(Clone, Copy, Default)]
struct Bc6Ix {
    mode: u8,
    ix: [i16; 16],
}

#[derive(Clone, Copy, Default)]
struct Bc7Ep {
    ctrl: u16,
    /// Per subset: R0 R1 G0 G1 B0 B1 A0 A1, left-aligned.
    rows: [[u16; 8]; 3],
}

#[derive(Clone, Copy, Default)]
struct Bc7Ix {
    bits: [u8; 2],
    ix: [[i16; 16]; 2],
}

/// The format's constant tables.
pub struct Tables {
    freq: [[u32; BUCKETS]; MODELS],
    /// Each bucket's first slot; 65536 past the model's last, and one more
    /// 65536 at the end so a bucket always has a next start.
    start: [[u32; BUCKETS + 1]; MODELS],
    /// Per model, the bucket of the first slot of each 256-slot window: the
    /// search for a slot's bucket starts there and seldom moves on.
    bucket: Box<[[u8; 256]; MODELS]>,
    /// ceil(2^32 / freq): exact division for the offsets inside a bucket.
    recip: [[u64; BUCKETS]; MODELS],
    /// The paged slot table of the fast decoder, made on first use; `None`
    /// when the tables are too fragmented for it (never the format's own).
    slots: std::sync::OnceLock<Option<Slots>>,
    rank1: [u8; 256],
    rank3a: [u8; 64],
    rank3c: [u8; 256],
    rank4: [u8; 64],
    rank5: [u8; 64],
    ctrl7: [u16; 512],
    bc1: Vec<Plain>,
    /// The BC1 dictionary in [`Bc1Block`] form.
    bc1_packed: Box<[Bc1Block]>,
    bc3: Vec<Plain>,
    bc4: Vec<Plain>,
    bc5: Vec<Plain>,
    bc6: Vec<(Bc6Ep, Bc6Ix)>,
    bc7: Vec<(Bc7Ep, Bc7Ix)>,
    /// Per control code and per dictionary entry, the packed BC7 forms.
    #[cfg(target_arch = "x86_64")]
    bc7_fast: std::sync::OnceLock<(Box<[bc7_fast::Control]>, Box<[bc7_fast::History]>)>,
}

// From elaboratecl/VIctory-AMD-4K 88b714c2: precomputed rANS slot table.
const SLOT_PAGE_BITS: u32 = 6;
const SLOT_PAGE_SIZE: usize = 1 << SLOT_PAGE_BITS;
const SLOT_PAGES: usize = 65536 / SLOT_PAGE_SIZE;

// The low 23 bits hold an offset. In a uniform page, the high byte
// holds the symbol. In a mixed page, each slot holds its own symbol.
const SLOT_OFFSET_MASK: u32 = (1 << 23) - 1;
const SLOT_MIXED: u32 = 1 << 23;

/// The rANS decode of every model as a table: per model, 1024 pages of 64
/// slots. A uniform page (one symbol) points at one entry with the symbol's
/// frequency and start; a mixed page at 64 entries, each with the slot's
/// frequency, 8-bit symbol and signed distance to the symbol's nearest edge
/// inside the page.
struct Slots {
    pages: Box<[[u32; SLOT_PAGES]]>,
    entries: Vec<u32>,
}

impl Slots {
    fn new(t: &Tables) -> Option<Self> {
        let mut pages = vec![[0u32; SLOT_PAGES]; MODELS].into_boxed_slice();
        let mut entries = Vec::new();
        let mut slots = vec![0u64; 65536];
        for (model, pages) in pages.iter_mut().enumerate() {
            let freq = &t.freq[model];
            let start = &t.start[model];
            // Symbol 0 starts at 1 with frequency f[0] - 1; slot 0 joins it.
            let zero = u64::from(freq[0] - 1) | 1 << 16;
            slots[..freq[0] as usize].fill(zero);
            for b in 1..model / 16 + 2 {
                let first = 1 << (b - 1);
                let f = freq[b] as usize;
                let range = &mut slots[start[b] as usize..start[b + 1] as usize];
                for (k, run) in range.chunks_exact_mut(f).enumerate() {
                    let at = start[b] as usize + k * f;
                    let entry = ((first + k) as u64) << 32 | (at as u64) << 16 | f as u64;
                    run.fill(entry);
                }
            }
            let mut last = None;
            for (j, (page, run)) in pages
                .iter_mut()
                .zip(slots.chunks_exact(SLOT_PAGE_SIZE))
                .enumerate()
            {
                let first = run[0];
                let offset = u32::try_from(entries.len()).ok()?;
                if offset + SLOT_PAGE_SIZE as u32 > SLOT_OFFSET_MASK {
                    return None;
                }
                // Starts are unique within a model, so matching ends imply a uniform page.
                if first == run[SLOT_PAGE_SIZE - 1] {
                    let n = if last == Some(first) {
                        offset - 1
                    } else {
                        entries.push(first as u32);
                        offset
                    };
                    *page = n | ((first >> 32) as u32) << 24;
                    last = Some(first);
                } else {
                    *page = offset | SLOT_MIXED;
                    last = None;
                    let base = (j * SLOT_PAGE_SIZE) as i32;
                    entries.extend(run.iter().enumerate().map(|(i, &entry)| {
                        let f = i32::from(entry as u16);
                        let start = i32::from((entry >> 16) as u16);
                        // At least one edge of each symbol in a mixed page lies
                        // inside the page. A negative remainder is relative to
                        // its end, so the decoder adds the frequency back.
                        let slot = base + i as i32;
                        let boundary = if start >= base && start <= slot {
                            start
                        } else {
                            start + f
                        };
                        let delta = (slot - boundary) as i8;
                        (u32::from(delta as u8) << 24) | ((entry >> 32) as u32) << 16 | f as u32
                    }));
                }
            }
        }
        Some(Self { pages, entries })
    }

    /// The symbol at state `x` (above [`LOW`]) and the next state.
    #[inline]
    fn decode(&self, model: u8, x: u32) -> (u8, u32) {
        let slot = x & 0xffff;
        let page = self.pages[usize::from(model)][(slot >> SLOT_PAGE_BITS) as usize];
        let base = (page & SLOT_OFFSET_MASK) as usize;
        let (f, remainder, symbol) = if page & SLOT_MIXED == 0 {
            let entry = self.entries[base];
            (
                entry & 0xffff,
                slot.wrapping_sub(entry >> 16),
                (page >> 24) as u8,
            )
        } else {
            let entry = self.entries[base + (slot as usize & (SLOT_PAGE_SIZE - 1))];
            let f = entry & 0xffff;
            let delta = (entry as i32) >> 24;
            let remainder = delta + (f as i32 & (delta >> 31));
            (f, remainder as u32, (entry >> 16) as u8)
        };
        (symbol, (x >> 16).wrapping_mul(f).wrapping_add(remainder))
    }
}

struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn bytes<const N: usize>(&mut self) -> [u8; N] {
        let (head, rest) = self.0.split_at(N);
        self.0 = rest;
        head.try_into().unwrap_or([0; N])
    }
    fn u8(&mut self) -> u8 {
        self.bytes::<1>()[0]
    }
    fn u16(&mut self) -> u16 {
        u16::from_le_bytes(self.bytes())
    }
}

impl Tables {
    /// The tables VIctory ships with.
    pub fn builtin() -> Result<Tables, Error> {
        let path = std::env::var_os("VICTORY_BCPACK_TABLES").ok_or(Error(
            "external format tables are not configured (VICTORY_BCPACK_TABLES)",
        ))?;
        let bytes = std::fs::read(path)
            .map_err(|_| Error("cannot read configured external format tables"))?;
        Tables::parse(&bytes)
    }

    /// Reads the table file: 128 x 9 u16 model frequencies (per bucket, the
    /// frequency of each of its symbols), the rank tables (BC1 256 B, BC3
    /// alpha 64 B and colour 256 B, BC4 64 B, BC5 64 B), 512 u16 BC7 control
    /// words, then 255 dictionary entries per format in format order: BC1
    /// 6 + 16 B, BC3 8 + 32 B, BC4 2 + 16 B, BC5 4 + 32 B, BC6H (u8 mode,
    /// 12 u16, u8 mode, 16 i16), BC7 (u16 control, 24 u16, 2 u8,
    /// 16 + 16 i16). Little-endian, no padding. Every model must tile 65536.
    pub fn parse(bytes: &[u8]) -> Result<Tables, Error> {
        // beta17: independent fix of BC7 dictionary entries read one slot off.
        // `VICTORY_BCPACK_DICT_ALL32=0` reads them as before (word skipped).
        let all32 = std::env::var("VICTORY_BCPACK_DICT_ALL32").map_or(true, |v| v.trim() != "0");
        Self::parse_with(bytes, all32)
    }

    /// [`Tables::parse`] with the BC7 dictionary layout chosen: `all32` reads
    /// the 32 index slots of an entry in order right after its two widths
    /// bytes, as the platform decoder does (the first of them, a word that
    /// usually repeats the widths, is pixel 0's index); `false` is the old
    /// reading, which skipped that word and shifted every index by one pixel.
    fn parse_with(bytes: &[u8], all32: bool) -> Result<Tables, Error> {
        if bytes.len() != TABLES_SIZE {
            return Err(Error("table file has the wrong size"));
        }
        let mut r = Reader(bytes);
        let mut freq = [[0u32; BUCKETS]; MODELS];
        let mut start = [[0u32; BUCKETS + 1]; MODELS];
        let mut bucket = Box::new([[0u8; 256]; MODELS]);
        let mut recip = [[0u64; BUCKETS]; MODELS];
        for m in 0..MODELS {
            for f in &mut freq[m] {
                *f = u32::from(r.u16());
            }
            // Model 16 g + shape has g + 2 buckets; bucket b > 0 holds 2^(b-1) symbols.
            let used = m / 16 + 2;
            let mut at = 0u32;
            for b in 0..used {
                if freq[m][b] == 0 {
                    return Err(Error("a model has an empty bucket"));
                }
                start[m][b] = at;
                recip[m][b] = (1u64 << 32).div_ceil(u64::from(freq[m][b]));
                at += freq[m][b] << b.saturating_sub(1);
            }
            if at != 1 << 16 {
                return Err(Error("a model does not tile 65536"));
            }
            start[m][used..].fill(1 << 16);
            for (window, b) in bucket[m].iter_mut().enumerate() {
                let first = (window as u32) << 8;
                *b = start[m][1..].iter().filter(|&&s| s <= first).count() as u8;
            }
        }
        let rank1 = r.bytes();
        let rank3a = r.bytes();
        let rank3c = r.bytes();
        let rank4 = r.bytes();
        let rank5 = r.bytes();
        let mut ctrl7 = [0u16; 512];
        for c in &mut ctrl7 {
            *c = r.u16();
        }
        let mut plain = |ep: usize, ix: usize| {
            (0..DICTIONARY)
                .map(|_| {
                    let mut p = Plain::default();
                    for v in &mut p.ep[..ep] {
                        *v = r.u8();
                    }
                    for v in &mut p.ix[..ix] {
                        *v = r.u8();
                    }
                    p
                })
                .collect::<Vec<_>>()
        };
        let bc1 = plain(6, 16);
        let bc3 = plain(8, 32);
        let bc4 = plain(2, 16);
        let bc5 = plain(4, 32);
        let bc6 = (0..DICTIONARY)
            .map(|_| {
                // The endpoint entry's mode byte plays no part in decoding.
                r.u8();
                let mut ep = Bc6Ep::default();
                for v in ep.e.as_flattened_mut() {
                    *v = r.u16();
                }
                let mut ix = Bc6Ix {
                    mode: r.u8(),
                    ..Default::default()
                };
                for v in &mut ix.ix {
                    *v = r.u16() as i16;
                }
                (ep, ix)
            })
            .collect();
        let bc7 = (0..DICTIONARY)
            .map(|_| {
                let mut ep = Bc7Ep {
                    ctrl: r.u16(),
                    ..Default::default()
                };
                for v in ep.rows.as_flattened_mut() {
                    *v = r.u16();
                }
                let mut ix = Bc7Ix {
                    bits: [r.u8(), r.u8()],
                    ..Default::default()
                };
                // beta17: independent fix of the slot order. The 32 index
                // words follow the widths in pixel order: set 0 pixels 0-15,
                // then set 1. The first word looks like the widths repeated,
                // but the decoder takes it as pixel 0's index (only its low
                // `bits[0]` bits count, see `add_index`).
                let flat = ix.ix.as_flattened_mut();
                if all32 {
                    for v in flat.iter_mut() {
                        *v = r.u16() as i16;
                    }
                } else {
                    // Old reading: that word skipped, 31 slots from pixel 0.
                    r.u16();
                    for v in &mut flat[..31] {
                        *v = r.u16() as i16;
                    }
                }
                (ep, ix)
            })
            .collect();
        Ok(Tables {
            freq,
            start,
            bucket,
            recip,
            slots: std::sync::OnceLock::new(),
            rank1,
            rank3a,
            rank3c,
            rank4,
            rank5,
            ctrl7,
            bc1_packed: bc1.iter().map(Bc1Block::from_plain).collect(),
            bc1,
            bc3,
            bc4,
            bc5,
            bc6,
            bc7,
            #[cfg(target_arch = "x86_64")]
            bc7_fast: std::sync::OnceLock::new(),
        })
    }
}

/// Unpacks `src` (BC number `bc`, 1 and 3-7) into `dst`, whose length gives
/// the block count. The stream carries no size: bytes after the last one the
/// lanes need are ignored, a stream that runs out is an error.
///
/// The decoder is chosen once per process ([`Path`]): `VICTORY_BCPACK_OLD=1`
/// (or `VICTORY_BCPACK_FAST=0`) runs the reference decoder; otherwise the
/// fast one, with AVX2 lane rounds when the CPU has AVX2 unless
/// `VICTORY_BCPACK_SIMD=0`. All give the same bytes.
pub fn decode(bc: u8, src: &[u8], dst: &mut [u8], tables: &Tables) -> Result<(), Error> {
    decode_with(Path::chosen(), bc, src, dst, tables)
}

// From elaboratecl/VIctory-AMD-4K 88b714c2 (VICTORY_BCPACK_OLD): a faster
// decoder that gives the same bytes. Reworked for Zen 2, where PDEP and PEXT
// are microcoded (tens to hundreds of cycles): the lane rounds use table
// shuffles instead of PDEP, and BC7 packing extracts field runs with shifts
// unless the CPU has a fast PEXT (see `bc7_fast::fast_pext`).
/// The decoders [`decode`] can run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Path {
    /// One lane step at a time with the bucket search; the reference.
    Old,
    /// One lane step at a time with the slot table, packed BC1/BC7 blocks.
    Scalar,
    /// [`Path::Scalar`] with the payload rounds on AVX2 (needs AVX2).
    Simd,
}

impl Path {
    fn chosen() -> Path {
        static PATH: std::sync::OnceLock<Path> = std::sync::OnceLock::new();
        *PATH.get_or_init(|| {
            let is = |name: &str, value: &str| std::env::var_os(name).is_some_and(|v| v == value);
            if is("VICTORY_BCPACK_OLD", "1") || is("VICTORY_BCPACK_FAST", "0") {
                Path::Old
            } else if !is("VICTORY_BCPACK_SIMD", "0") && Path::simd_available() {
                Path::Simd
            } else {
                Path::Scalar
            }
        })
    }

    fn simd_available() -> bool {
        #[cfg(target_arch = "x86_64")]
        {
            std::is_x86_feature_detected!("avx2")
        }
        #[cfg(not(target_arch = "x86_64"))]
        {
            false
        }
    }
}

fn decode_with(
    path: Path,
    bc: u8,
    src: &[u8],
    dst: &mut [u8],
    tables: &Tables,
) -> Result<(), Error> {
    let block = match bc {
        1 | 4 => 8,
        3 | 5 | 6 | 7 => 16,
        _ => return Err(Error("unsupported BC format")),
    };
    if dst.is_empty() || !dst.len().is_multiple_of(block) {
        return Err(Error("destination is not a whole number of blocks"));
    }
    let blocks = dst.len() / block;
    let (widths, per): (&[u8], usize) = match bc {
        1 => (&[7, 7, 4, 5, 4, 4, 5, 4, 7, 7, 7, 7], 1),
        3 => (&[3, 3, 7, 5, 5, 5, 5, 4, 5, 4, 7, 7], 2),
        4 => (&[7, 7, 7, 7, 5, 5, 5, 5, 5, 5, 5, 5], 1),
        5 => (&[3, 3, 7, 7, 5, 5, 5, 5, 5, 5, 5, 5], 2),
        6 => (&[3, 3, 7, 7, 7, 4, 4, 4, 5, 5, 5, 7, 7, 7, 7, 4], 2),
        _ => (&[3, 3, 7, 7, 7, 7, 7, 6, 6, 4, 5, 7, 7, 7, 7, 4], 2),
    };
    let stride = widths.len() * per;
    let mut records = vec![0u8; blocks * stride];
    let slots = match path {
        Path::Old => None,
        _ => tables.slots.get_or_init(|| Slots::new(tables)).as_ref(),
    };
    if let Some(slots) = slots {
        fast_lanes(slots, path == Path::Simd, widths, per, src, &mut records)?;
    } else {
        let mut next = src.iter().copied();
        lanes(tables, widths, per, blocks, |_| next.next(), &mut records)?;
    }
    let fast = path != Path::Old;
    #[cfg(target_arch = "x86_64")]
    if bc == 7 && fast {
        let (controls, dictionary) = tables.bc7_fast.get_or_init(|| {
            (
                tables
                    .ctrl7
                    .iter()
                    .copied()
                    .map(bc7_fast::Control::new)
                    .collect(),
                tables
                    .bc7
                    .iter()
                    .map(bc7_fast::History::from_dictionary)
                    .collect(),
            )
        });
        return bc7_fast::decode(
            records.as_chunks::<32>().0,
            dst.as_chunks_mut::<16>().0,
            controls,
            dictionary,
            bc7_fast::fast_pext(),
        );
    }
    let records = records.chunks_exact(stride);
    let out = dst.chunks_exact_mut(block);
    let t = tables;
    match bc {
        1 if fast => bc1_blocks(records, out, t),
        1 => plain(records, out, &t.bc1, &BC1, |s| bc1_residual(t, s), bc1_pack),
        3 => plain(records, out, &t.bc3, &BC3, |s| bc3_residual(t, s), bc3_pack),
        4 => plain(records, out, &t.bc4, &BC4, |s| bc4_residual(t, s), bc4_pack),
        5 => plain(records, out, &t.bc5, &BC5, |s| bc5_residual(t, s), bc5_pack),
        6 => bc6(records, out, &t.bc6),
        _ => bc7(records, out, t),
    }
}

/// [`lanes`] with the slot table; with `simd`, the rounds in which every
/// lane is inside a payload run on AVX2.
fn fast_lanes(
    slots: &Slots,
    simd: bool,
    widths: &[u8],
    per: usize,
    src: &[u8],
    records: &mut [u8],
) -> Result<(), Error> {
    #[cfg(target_arch = "x86_64")]
    if simd && std::is_x86_feature_detected!("avx2") {
        // SAFETY: AVX2 was detected; `decode` only gives these layouts.
        return unsafe {
            match (widths.len(), per) {
                (12, 1) => avx2::decode::<12, 1>(slots, widths, src, records),
                (12, 2) => avx2::decode::<12, 2>(slots, widths, src, records),
                (16, 2) => avx2::decode::<16, 2>(slots, widths, src, records),
                _ => unreachable!("invalid lane layout"),
            }
        };
    }
    let _ = simd;
    let mut next = src.iter().copied();
    let blocks = records.len() / (widths.len() * per);
    scheduled_lanes(
        widths,
        per,
        blocks,
        |_| next.next(),
        records,
        |lane| lane.step_fast(slots),
    )
}

// Lanes.

#[derive(Clone, Copy, Default)]
struct Lane {
    /// Symbol bits - 1 at the full alphabet.
    width: u8,
    /// 0 header, 1 length (low byte), 2 length high byte, 3 payload.
    phase: u8,
    long: bool,
    reset: bool,
    model: u8,
    need: bool,
    latch: Option<u8>,
    out: Option<u8>,
    stalled: bool,
    x: u32,
    left: u32,
}

impl Lane {
    /// [`Lane::step`] with the paged slot table instead of the bucket search.
    #[inline(always)]
    fn step_fast(&mut self, slots: &Slots) {
        self.step_with(|model, x| slots.decode(model, x));
    }

    /// One step: take the latched byte (header, length or payload) and
    /// decode at most one symbol.
    fn step(&mut self, t: &Tables) {
        self.step_with(|model, x| {
            let freq = &t.freq[usize::from(model)];
            let start = &t.start[usize::from(model)];
            let slot = x & 0xffff;
            // The bucket: starts are ascending, and 65536 past the model's last.
            let b = bucket_of(t, model, slot);
            // Bucket 0 holds symbol 0, which owns slots 1 .. f[0] - 1 (slot 0
            // is never used). Bucket b > 0 holds 2^(b-1) symbols of frequency
            // f[b] from start[b] on; offset and frequency are below 2^16, where
            // the reciprocal divides exactly.
            let (sym, f, rem) = if b == 0 {
                (0, freq[0] - 1, slot.wrapping_sub(1))
            } else {
                let offset = slot - start[b];
                let q = ((u64::from(offset) * t.recip[usize::from(model)][b]) >> 32) as u32;
                ((1u32 << (b - 1)) + q, freq[b], offset - q * freq[b])
            };
            (sym as u8, (x >> 16).wrapping_mul(f).wrapping_add(rem))
        });
    }

    /// The lane's state machine; `symbol` decodes one symbol of `model` from
    /// a state above [`LOW`] and gives the next state.
    #[inline(always)]
    fn step_with(&mut self, mut symbol: impl FnMut(u8, u32) -> (u8, u32)) {
        if self.phase != 3 {
            let Some(b) = self.latch.take() else {
                return;
            };
            self.need = true;
            match self.phase {
                0 => {
                    // The top two bits shrink the alphabet; width >= 3.
                    let group = self.width - (b >> 6);
                    self.model = group * 16 + (b & 15);
                    self.reset = b & 0x10 != 0;
                    self.long = b & 0x20 != 0;
                    self.left = 0;
                    self.phase = 1;
                }
                1 if self.long => {
                    self.left = b.into();
                    self.phase = 2;
                }
                1 => {
                    self.left = u32::from(b) + 1;
                    self.phase = 3;
                }
                _ => {
                    self.left = (u32::from(b) << 8 | self.left) + 257;
                    self.phase = 3;
                }
            }
            return;
        }
        let mut x = self.x;
        let refill = if x < LOW { self.latch.take() } else { None };
        if let Some(b) = refill {
            self.left = self.left.wrapping_sub(1);
            x = x << 8 | u32::from(b);
        }
        self.need = self.left != 0 && self.latch.is_none();
        if x > LOW {
            let (sym, state) = symbol(self.model, x);
            self.x = state;
            self.out = Some(sym);
        } else if self.left != 0 || (refill.is_some() && x < LOW) {
            // A final byte that still leaves x below LOW goes through the
            // drain phase for one step before this lane asks for a header.
            self.x = x;
        } else {
            self.phase = 0;
            self.need = self.latch.is_none();
            self.x = if self.reset { 0 } else { x };
        }
    }
}

/// The bucket holding `slot` (below 65536): the last whose start is at or
/// below it. The window table gives the bucket of the window's first slot;
/// later buckets that start inside the window are stepped over.
#[inline]
fn bucket_of(t: &Tables, model: u8, slot: u32) -> usize {
    let start = &t.start[usize::from(model)];
    let mut b = usize::from(t.bucket[usize::from(model)][(slot >> 8) as usize]);
    while start[b + 1] <= slot {
        b += 1;
    }
    b
}

/// Decodes `per` symbols per block on every lane into `records` (one record
/// of `widths.len() * per` symbols per block), taking input from `fetch`
/// (given the lane that takes the byte) in the order of the schedule: each
/// round the lanes step in order and take at most 8 bytes between them.
/// This is the reference decoder (`VICTORY_BCPACK_OLD=1`); [`fast_lanes`]
/// decodes the same symbols from the same bytes.
fn lanes(
    t: &Tables,
    widths: &[u8],
    per: usize,
    blocks: usize,
    fetch: impl FnMut(usize) -> Option<u8>,
    records: &mut [u8],
) -> Result<(), Error> {
    scheduled_lanes(widths, per, blocks, fetch, records, |lane| lane.step(t))
}

fn scheduled_lanes(
    widths: &[u8],
    per: usize,
    blocks: usize,
    mut fetch: impl FnMut(usize) -> Option<u8>,
    records: &mut [u8],
    mut step: impl FnMut(&mut Lane),
) -> Result<(), Error> {
    let mut lanes = [Lane::default(); 16];
    let lanes = &mut lanes[..widths.len()];
    for (lane, &width) in lanes.iter_mut().zip(widths) {
        lane.width = width;
        lane.need = true;
    }
    let mut state = Schedule::default();
    let symbols = blocks * per;
    while state.symbol < symbols {
        state.scalar_round(lanes, per, symbols, &mut fetch, records, &mut step)?;
    }
    Ok(())
}

/// Where the schedule stands: the symbol position every lane works on, the
/// lanes that delivered it, and the rounds without progress.
#[derive(Default)]
struct Schedule {
    symbol: usize,
    done: u32,
    idle: u32,
}

impl Schedule {
    /// One round of the schedule, one lane step at a time.
    #[inline(always)]
    fn scalar_round(
        &mut self,
        lanes: &mut [Lane],
        per: usize,
        symbols: usize,
        mut fetch: impl FnMut(usize) -> Option<u8>,
        records: &mut [u8],
        mut step: impl FnMut(&mut Lane),
    ) -> Result<(), Error> {
        let full = (1u32 << lanes.len()) - 1;
        // Where symbol `symbol` of lane 0 goes; lane j's is `per * j` further on.
        let at = self.symbol / per * lanes.len() * per + self.symbol % per;
        let (mut taken, mut moved) = (0, false);
        for (j, lane) in lanes.iter_mut().enumerate() {
            let bit = 1 << j;
            let before = taken;
            if !lane.stalled {
                step(lane);
            }
            // A lane may still need the tail of its current payload after its
            // last symbol. Once both are exhausted it cannot start a header.
            if self.symbol + 1 == symbols && self.done & bit != 0 && lane.left == 0 {
                continue;
            }
            let waiting = lane.out.is_some() && self.done & bit != 0;
            if lane.need && !waiting && taken < ROUND_BYTES {
                // Past the end nothing arrives; in a valid stream only finished lanes ask there.
                if let Some(b) = fetch(j) {
                    lane.latch = Some(b);
                    taken += 1;
                }
            }
            lane.stalled = (lane.need && before >= ROUND_BYTES) || waiting;
            if !lane.stalled
                && let Some(sym) = lane.out.take()
            {
                records[at + j * per] = sym;
                self.done |= bit;
                moved = true;
            }
        }
        if self.done == full {
            self.symbol += 1;
            self.done = 0;
            moved = true;
        }
        self.progress(taken > 0 || moved)
    }

    /// Nothing read and nothing delivered for a few rounds: no lane can go on.
    #[inline(always)]
    fn progress(&mut self, moved: bool) -> Result<(), Error> {
        self.idle = if moved { 0 } else { self.idle + 1 };
        if self.idle > 3 {
            return Err(Error("the stream ends early or is corrupt"));
        }
        Ok(())
    }
}

// Blocks.

/// The record's endpoint and index references.
fn references(s: &[u8], paired: bool) -> (usize, usize) {
    let (d, ix) = if paired {
        (interleave(s[0], s[1]), interleave(s[2], s[3]))
    } else {
        (s[0], s[1])
    };
    let delta = (d >> 1) ^ (d & 1).wrapping_neg();
    (usize::from(ix.wrapping_add(delta)), usize::from(ix))
}

/// Two 4-bit symbols, the first on the even bits.
fn interleave(a: u8, b: u8) -> u8 {
    let spread = |v: u8| (0..4).fold(0, |acc, k| acc | (v >> k & 1) << (2 * k));
    spread(a) | spread(b) << 1
}

/// Block `i`'s reference `r`: 0 none, else `r` blocks back, before the first
/// block into the dictionary.
fn pick<'a, T>(i: usize, r: usize, history: &'a [T], dictionary: &'a [T], zero: &'a T) -> &'a T {
    match r {
        0 => zero,
        r if r <= i => &history[(i - r) % HISTORY],
        r => &dictionary[r - i - 1],
    }
}

/// Zigzag residual (0, -1, 1, -2, ...) modulo 2^bits.
fn zz(v: u8, bits: u32) -> u8 {
    let mask = ((1u32 << bits) - 1) as u8;
    ((v >> 1) ^ if v & 1 != 0 { mask } else { 0 }) & mask
}

/// Element widths of the plain formats' endpoints and indices.
struct Widths {
    ep: [u8; 8],
    ix: [u8; 32],
    paired: bool,
}

const fn widths(ep: [u8; 8], ix3: usize, ix2: usize, paired: bool) -> Widths {
    let mut ix = [0; 32];
    let mut k = 0;
    while k < ix3 + ix2 {
        ix[k] = if k < ix3 { 3 } else { 2 };
        k += 1;
    }
    Widths { ep, ix, paired }
}

const BC1: Widths = widths([5, 6, 5, 5, 6, 5, 0, 0], 0, 16, false);
const BC3: Widths = widths([5, 6, 5, 5, 6, 5, 8, 8], 16, 16, true);
const BC4: Widths = widths([8, 8, 0, 0, 0, 0, 0, 0], 16, 0, false);
const BC5: Widths = widths([8, 8, 8, 8, 0, 0, 0, 0], 32, 0, true);

fn plain<'a>(
    records: impl Iterator<Item = &'a [u8]>,
    out: impl Iterator<Item = &'a mut [u8]>,
    dictionary: &[Plain],
    w: &Widths,
    residual: impl Fn(&[u8]) -> Plain,
    pack: fn(&Plain, &mut [u8]),
) -> Result<(), Error> {
    let mut history = vec![Plain::default(); HISTORY];
    let zero = Plain::default();
    for (i, (s, block)) in records.zip(out).enumerate() {
        let (ep_ref, ix_ref) = references(s, w.paired);
        let ep_ref = &pick(i, ep_ref, &history, dictionary, &zero).ep;
        let ix_ref = &pick(i, ix_ref, &history, dictionary, &zero).ix;
        let mut v = residual(s);
        for ((v, r), bits) in v.ep.iter_mut().zip(ep_ref).zip(w.ep) {
            *v = v.wrapping_add(*r) & ((1u16 << bits) - 1) as u8;
        }
        for ((v, r), bits) in v.ix.iter_mut().zip(ix_ref).zip(w.ix) {
            *v = v.wrapping_add(*r) & ((1u8 << bits) - 1);
        }
        history[i % HISTORY] = v;
        pack(&v, block);
    }
    Ok(())
}

/// 2-bit index residuals: one symbol per 2x2 quad.
fn quads(rank: &[u8; 256], s: &[u8], ix: &mut [u8]) {
    for (q, &sym) in s.iter().enumerate() {
        let v = rank[usize::from(sym)];
        let base = (q >> 1) * 8 + (q & 1) * 2;
        for (k, p) in [0, 1, 4, 5].into_iter().enumerate() {
            ix[base + p] = v >> (2 * k) & 3;
        }
    }
}

/// 3-bit index residuals: one symbol per two pixels in raster order.
fn pairs(rank: &[u8; 64], s: &[u8], ix: &mut [u8]) {
    for (k, &sym) in s.iter().enumerate() {
        let v = rank[usize::from(sym & 63)];
        ix[2 * k] = v & 7;
        ix[2 * k + 1] = v >> 4 & 7;
    }
}

// From elaboratecl/VIctory-AMD-4K 88b714c2: packed BC1 reconstruction.
/// BC1 history in block order, with indices numbered along the endpoint line.
#[derive(Clone, Copy, Default)]
struct Bc1Block {
    endpoints: u32,
    indices: u32,
}

impl Bc1Block {
    fn from_plain(p: &Plain) -> Self {
        let endpoints = bc1_endpoints([p.ep[0], p.ep[1], p.ep[2], p.ep[3], p.ep[4], p.ep[5]]);
        let indices = p.ix[..16]
            .iter()
            .enumerate()
            .fold(0u32, |bits, (i, &v)| bits | u32::from(v & 3) << (2 * i));
        Self { endpoints, indices }
    }
}

fn bc1_endpoints([r0, g0, b0, r1, g1, b1]: [u8; 6]) -> u32 {
    let rgb565 =
        |r: u8, g: u8, b: u8| u32::from(r & 31) << 11 | u32::from(g & 63) << 5 | u32::from(b & 31);
    rgb565(r0, g0, b0) | rgb565(r1, g1, b1) << 16
}

/// Adds corresponding packed fields modulo their widths. The carry out of
/// each low part toggles only that field's high bit.
#[inline]
fn add_fields(a: u32, b: u32, high: u32) -> u32 {
    ((a & !high) + (b & !high)) ^ ((a ^ b) & high)
}

fn bc1_blocks<'a>(
    records: impl Iterator<Item = &'a [u8]>,
    out: impl Iterator<Item = &'a mut [u8]>,
    t: &Tables,
) -> Result<(), Error> {
    const INDEX_HIGH: u32 = 0xaaaa_aaaa;
    const ENDPOINT_HIGH: u32 = 0x8410_8410;
    let zero = Bc1Block::default();
    let mut history = [zero; HISTORY];
    for (i, (s, block)) in records.zip(out).enumerate() {
        let [_, _, r0, g0, b0, r1, g1, b1, q0, q1, q2, q3] =
            *<&[u8; 12]>::try_from(s).map_err(|_| Error("BC1 record of the wrong size"))?;
        let (ep_ref, ix_ref) = references(s, false);
        let ep_base = pick(i, ep_ref, &history, &t.bc1_packed, &zero).endpoints;
        let ix_base = pick(i, ix_ref, &history, &t.bc1_packed, &zero).indices;
        let residual = bc1_endpoints([
            zz(r0, 5),
            zz(g0, 6),
            zz(b0, 5),
            zz(r1, 5),
            zz(g1, 6),
            zz(b1, 5),
        ]);
        let quad_pair = |a: u8, b: u8| {
            let a = u32::from(t.rank1[usize::from(a)]);
            let b = u32::from(t.rank1[usize::from(b)]);
            (a & 0x0f) | (b & 0x0f) << 4 | (a & 0xf0) << 4 | (b & 0xf0) << 8
        };
        let endpoints = add_fields(ep_base, residual, ENDPOINT_HIGH);
        let indices = add_fields(
            ix_base,
            quad_pair(q0, q1) | quad_pair(q2, q3) << 16,
            INDEX_HIGH,
        );
        history[i % HISTORY] = Bc1Block { endpoints, indices };
        // Map 0, 1, 2, 3 to 0, 2, 3, 1.
        let codes = (indices & INDEX_HIGH) >> 1 | ((indices ^ (indices << 1)) & INDEX_HIGH);
        block.copy_from_slice(&(u64::from(endpoints) | u64::from(codes) << 32).to_le_bytes());
    }
    Ok(())
}

fn bc1_residual(t: &Tables, s: &[u8]) -> Plain {
    let mut v = Plain::default();
    for (k, bits) in [5, 6, 5, 5, 6, 5].into_iter().enumerate() {
        v.ep[k] = zz(s[2 + k], bits);
    }
    quads(&t.rank1, &s[8..12], &mut v.ix);
    v
}

fn bc3_residual(t: &Tables, s: &[u8]) -> Plain {
    // Colour lanes carry each channel's two endpoints together.
    let mut v = Plain {
        ep: [
            zz(s[14], 5),
            zz(s[16], 6),
            zz(s[18], 5),
            zz(s[15], 5),
            zz(s[17], 6),
            zz(s[19], 5),
            zz(s[4], 8),
            zz(s[5], 8),
        ],
        ..Default::default()
    };
    pairs(&t.rank3a, &s[6..14], &mut v.ix[..16]);
    quads(&t.rank3c, &s[20..24], &mut v.ix[16..]);
    v
}

fn bc4_residual(t: &Tables, s: &[u8]) -> Plain {
    let mut v = Plain::default();
    v.ep[..2].copy_from_slice(&[zz(s[2], 8), zz(s[3], 8)]);
    pairs(&t.rank4, &s[4..12], &mut v.ix[..16]);
    v
}

fn bc5_residual(t: &Tables, s: &[u8]) -> Plain {
    let mut v = Plain::default();
    for k in 0..4 {
        v.ep[k] = zz(s[4 + k], 8);
    }
    pairs(&t.rank5, &s[8..24], &mut v.ix);
    v
}

/// Indices along the endpoint line -> BC1 and BC4 codes.
const BC1_CODE: [u32; 4] = [0, 2, 3, 1];
const BC4_CODE: [u64; 8] = [0, 2, 3, 4, 5, 6, 7, 1];

fn bc1_color(ep: &[u8], ix: &[u8], out: &mut [u8]) {
    let c0 = u16::from(ep[0]) << 11 | u16::from(ep[1]) << 5 | u16::from(ep[2]);
    let c1 = u16::from(ep[3]) << 11 | u16::from(ep[4]) << 5 | u16::from(ep[5]);
    let bits = (0..16).fold(0, |acc, p| {
        acc | BC1_CODE[usize::from(ix[p] & 3)] << (2 * p)
    });
    out[..2].copy_from_slice(&c0.to_le_bytes());
    out[2..4].copy_from_slice(&c1.to_le_bytes());
    out[4..8].copy_from_slice(&bits.to_le_bytes());
}

/// BC4 half: endpoints are kept 128 below their stored value.
fn bc4_alpha(e0: u8, e1: u8, ix: &[u8], out: &mut [u8]) {
    let bits = (0..16).fold(0u64, |acc, p| {
        acc | BC4_CODE[usize::from(ix[p] & 7)] << (16 + 3 * p)
    });
    let v = u64::from(e0 ^ 0x80) | u64::from(e1 ^ 0x80) << 8 | bits;
    out[..8].copy_from_slice(&v.to_le_bytes());
}

fn bc1_pack(v: &Plain, out: &mut [u8]) {
    bc1_color(&v.ep, &v.ix, out);
}

fn bc3_pack(v: &Plain, out: &mut [u8]) {
    bc4_alpha(v.ep[6], v.ep[7], &v.ix[..16], &mut out[..8]);
    bc1_color(&v.ep, &v.ix[16..], &mut out[8..]);
}

fn bc4_pack(v: &Plain, out: &mut [u8]) {
    bc4_alpha(v.ep[0], v.ep[1], &v.ix, out);
}

fn bc5_pack(v: &Plain, out: &mut [u8]) {
    bc4_alpha(v.ep[0], v.ep[1], &v.ix[..16], &mut out[..8]);
    bc4_alpha(v.ep[2], v.ep[3], &v.ix[16..], &mut out[8..]);
}

/// A byte's even and odd bits as two zigzag-coded 4-bit residuals.
fn nibbles(b: u8, odd_first: bool) -> [i16; 2] {
    let half = |v: u8| (0..4).fold(0u8, |acc, k| acc | (v >> (2 * k) & 1) << k);
    let z = |u: u8| i16::from(u >> 1) ^ -i16::from(u & 1);
    let (even, odd) = (z(half(b)), z(half(b >> 1)));
    if odd_first { [odd, even] } else { [even, odd] }
}

/// Index residual plus reference, both left-aligned to 16 bits at their own
/// widths, back to `bits` bits (signed).
fn add_index(cur: i16, bits: u8, refv: i16, ref_bits: u8) -> i16 {
    let up = |v: i16, b: u8| {
        if b == 0 || b > 16 {
            0
        } else {
            (v as u16) << (16 - b)
        }
    };
    let sum = up(cur, bits).wrapping_add(up(refv, ref_bits)) as i16;
    if bits == 0 { 0 } else { sum >> (16 - bits) }
}

/// Little-endian bit writer for one 128-bit block.
#[derive(Default)]
struct Bits {
    v: u128,
    at: u32,
}

impl Bits {
    fn put(&mut self, value: u64, n: u32) {
        if n > 0 && self.at < 128 {
            self.v |= (u128::from(value) & ((1u128 << n) - 1)) << self.at;
        }
        self.at += n;
    }
}

// BC7.

/// Public BC7 anchor indices: second subset of two; second and third of three.
const ANCHOR2: [u8; 64] = [
    15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 2, 8, 2, 2, 8, 8, 15, 2, 8,
    2, 2, 8, 8, 2, 2, 15, 15, 6, 8, 2, 8, 15, 15, 2, 8, 2, 2, 2, 15, 15, 6, 6, 2, 6, 8, 15, 15, 2,
    2, 15, 15, 15, 15, 15, 2, 2, 15,
];
const ANCHOR3A: [u8; 64] = [
    3, 3, 15, 15, 8, 3, 15, 15, 8, 8, 6, 6, 6, 5, 3, 3, 3, 3, 8, 15, 3, 3, 6, 10, 5, 8, 8, 6, 8, 5,
    15, 15, 8, 15, 3, 5, 6, 10, 8, 15, 15, 3, 15, 5, 15, 15, 15, 15, 3, 15, 5, 5, 5, 8, 5, 10, 5,
    10, 8, 13, 15, 12, 3, 3,
];
const ANCHOR3B: [u8; 64] = [
    15, 8, 8, 3, 15, 15, 3, 8, 15, 15, 15, 15, 15, 15, 15, 8, 15, 8, 15, 3, 15, 8, 15, 8, 3, 15, 6,
    10, 15, 15, 10, 8, 15, 3, 15, 10, 10, 8, 9, 10, 6, 15, 8, 15, 3, 6, 6, 8, 15, 3, 15, 15, 15,
    15, 15, 15, 15, 15, 15, 15, 3, 15, 15, 8,
];

/// Endpoint bits of R G B A per mode (public), before p-bits and rotation.
const BC7_BITS: [[u8; 4]; 8] = [
    [4, 4, 4, 0],
    [6, 6, 6, 0],
    [5, 5, 5, 0],
    [7, 7, 7, 0],
    [5, 5, 5, 6],
    [7, 7, 7, 8],
    [7, 7, 7, 7],
    [5, 5, 5, 5],
];
/// Index bits of the primary and secondary sets per mode.
const BC7_INDEX: [[u8; 2]; 8] = [
    [3, 0],
    [3, 0],
    [2, 0],
    [2, 0],
    [3, 2],
    [2, 2],
    [4, 0],
    [2, 0],
];

fn pbits(mode: u16) -> bool {
    matches!(mode, 0 | 1 | 3 | 6 | 7)
}

/// Channel rotation bits; only BC7 modes 4 and 5 have a rotation field.
fn rotation(ctrl: u16) -> usize {
    if matches!(ctrl & 7, 4 | 5) {
        usize::from(ctrl >> 3 & 3)
    } else {
        0
    }
}

/// Channel precisions: the p-bit is red's lowest bit; rotation swaps alpha
/// with the rotated channel.
fn bc7_precision(ctrl: u16) -> [u8; 4] {
    let (mode, rot) = (ctrl & 7, rotation(ctrl));
    let mut p = BC7_BITS[usize::from(mode)];
    if rot != 0 {
        p.swap(3, rot - 1);
    } else if pbits(mode) {
        p[0] += 1;
    }
    p
}

thread_local! {
    /// Per-thread BC7 history ring, reused across calls ([`history_reuse`]).
    static BC7_HISTORY: std::cell::RefCell<Vec<(Bc7Ep, Bc7Ix)>> = const { std::cell::RefCell::new(Vec::new()) };
    /// Per-thread BC6H history ring, reused across calls ([`history_reuse`]).
    static BC6_HISTORY: std::cell::RefCell<Vec<(Bc6Ep, Bc6Ix)>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// `VICTORY_BC_HISTORY_REUSE=1` (off): the BC7 and BC6H history rings are
/// kept per thread instead of allocated and zeroed at every call. [`pick`]
/// reads only slots written earlier in the same call, so the answer is the
/// same. From Darner (TrustNo1, GPL-3.0) bfc8c50 via the tyr0nsur/Darner
/// mirror.
fn history_reuse() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("VICTORY_BC_HISTORY_REUSE").is_some_and(|v| v == "1"))
}

/// Runs `f` with a history ring of [`HISTORY`] entries: the thread's own
/// (`ring`) under [`history_reuse`], else a new one.
fn with_history<T: Clone + Default + 'static, R>(
    ring: &'static std::thread::LocalKey<std::cell::RefCell<Vec<T>>>,
    f: impl FnOnce(&mut [T]) -> R,
) -> R {
    if history_reuse() {
        let mut own = ring.with(|cell| {
            cell.try_borrow_mut()
                .ok()
                .map(|mut v| std::mem::take(&mut *v))
        });
        if let Some(v) = own.as_mut() {
            if v.len() != HISTORY {
                *v = vec![T::default(); HISTORY];
            }
            let r = f(v);
            let v = own.take().unwrap_or_default();
            ring.with(|cell| {
                if let Ok(mut slot) = cell.try_borrow_mut() {
                    *slot = v;
                }
            });
            return r;
        }
    }
    let mut v = vec![T::default(); HISTORY];
    f(&mut v)
}

fn bc7<'a>(
    records: impl Iterator<Item = &'a [u8]>,
    out: impl Iterator<Item = &'a mut [u8]>,
    t: &Tables,
) -> Result<(), Error> {
    with_history(&BC7_HISTORY, |history| bc7_with(records, out, t, history))
}

fn bc7_with<'a>(
    records: impl Iterator<Item = &'a [u8]>,
    out: impl Iterator<Item = &'a mut [u8]>,
    t: &Tables,
    history: &mut [(Bc7Ep, Bc7Ix)],
) -> Result<(), Error> {
    let zero = (Bc7Ep::default(), Bc7Ix::default());
    for (i, (s, block)) in records.zip(out).enumerate() {
        let (ep_ref, ix_ref) = references(s, true);
        let ctrl = t.ctrl7[usize::from(s[31] & 15) << 5 | usize::from(s[30] & 31)];
        if ctrl == 0 {
            return Err(Error("unused BC7 control code"));
        }
        let mode = usize::from(ctrl & 7);
        let subsets = usize::from((ctrl & 0xff) >> 6);
        let prec = bc7_precision(ctrl);
        let three = subsets == 3;
        let or0 = |v: u8| if three { 0 } else { v };
        let if3 = |v: u8| if three { v } else { 0 };
        let stored = [
            [s[4], s[5], s[6], s[7], s[8], s[9], or0(s[10]), or0(s[11])],
            [
                s[12],
                s[13],
                s[14],
                s[15],
                s[16],
                s[17],
                or0(s[18]),
                or0(s[19]),
            ],
            [
                s[20],
                s[21],
                if3(s[10]),
                if3(s[11]),
                if3(s[18]),
                if3(s[19]),
                0,
                0,
            ],
        ];
        let r = &pick(i, ep_ref, &history, &t.bc7, &zero).0;
        let mut ep = Bc7Ep {
            ctrl,
            ..Default::default()
        };
        // Rows the reference lacks build on its first row.
        let common = subsets.min(usize::from((r.ctrl & 0xff) >> 6));
        let columns = if prec[3] > 0 { 8 } else { 6 };
        for c in 0..columns {
            let p = prec[c / 2];
            if p == 0 {
                continue;
            }
            let mask = 0xffffu16 << (16 - p);
            for (row, st) in stored.iter().enumerate().take(subsets) {
                let v = st[c];
                let residual =
                    (u16::from(v >> 1) ^ (v & 1).wrapping_neg() as i8 as u16) << (16 - p);
                let base = r.rows[if row < common { row } else { 0 }][c] & mask;
                ep.rows[row][c] = base.wrapping_add(residual);
            }
        }
        let bits = BC7_INDEX[mode];
        let rx = &pick(i, ix_ref, &history, &t.bc7, &zero).1;
        let mut ix = Bc7Ix {
            bits,
            ..Default::default()
        };
        for (set, offsets) in [[22, 24, 26, 28], [12, 14, 16, 20]].into_iter().enumerate() {
            if bits[set] == 0 {
                continue;
            }
            for (k, o) in offsets.into_iter().enumerate() {
                for (b, &byte) in s[o..o + 2].iter().enumerate() {
                    let pair = nibbles(byte, k < 3);
                    for (h, &v) in pair.iter().enumerate() {
                        let p = 4 * k + 2 * b + h;
                        ix.ix[set][p] = add_index(v, bits[set], rx.ix[set][p], rx.bits[set]);
                    }
                }
            }
        }
        history[i % HISTORY] = (ep, ix);
        bc7_pack(&ep, &ix, prec, block);
    }
    Ok(())
}

fn bc7_pack(ep: &Bc7Ep, ix: &Bc7Ix, prec: [u8; 4], out: &mut [u8]) {
    let ctrl = ep.ctrl;
    let mode = ctrl & 7;
    let subsets = usize::from((ctrl & 0xff) >> 6);
    let part = usize::from(ctrl >> 8 & 63);
    let rot = rotation(ctrl);
    let mut w = Bits::default();
    w.put(1 << mode, u32::from(mode) + 1);
    match mode {
        0 => w.put(part as u64, 4),
        1 | 2 | 3 | 7 => w.put(part as u64, 6),
        4 => {
            w.put(rot as u64, 2);
            w.put(u64::from(ctrl >> 5 & 1), 1);
        }
        5 => w.put(rot as u64, 2),
        _ => {}
    }
    let ends = 2 * subsets;
    let field = |row: usize, col: usize, p: u8| u64::from(ep.rows[row][col] >> (16 - p));
    let mut order = [0, 1, 2, 3];
    if rot != 0 {
        order.swap(3, rot - 1);
    }
    for ch in order {
        let p = prec[ch];
        if p == 0 {
            continue;
        }
        let drop = u32::from(ch == 0 && pbits(mode));
        for e in 0..ends {
            w.put(field(e / 2, 2 * ch + e % 2, p) >> drop, u32::from(p) - drop);
        }
    }
    match mode {
        1 => (0..subsets).for_each(|row| w.put(field(row, 0, prec[0]) & 1, 1)),
        m if pbits(m) => (0..ends).for_each(|e| w.put(field(e / 2, e % 2, prec[0]) & 1, 1)),
        _ => {}
    }
    let anchors: &[u8] = match subsets {
        2 => &[0, ANCHOR2[part]],
        3 => &[0, ANCHOR3A[part], ANCHOR3B[part]],
        _ => &[0],
    };
    let mut indices = |set: usize| {
        let bits = ix.bits[set];
        for (p, &v) in ix.ix[set].iter().enumerate() {
            let n = u32::from(bits) - u32::from(anchors.contains(&(p as u8)));
            w.put(u64::from(v as u16), n);
        }
    };
    match mode {
        4 => {
            indices(1);
            indices(0);
        }
        5 => {
            indices(0);
            indices(1);
        }
        _ => indices(0),
    }
    out.copy_from_slice(&w.v.to_le_bytes());
}

// BC6H.

/// Bits of endpoint 0, then of the other endpoints' R, G, B, per mode 1-14.
const BC6_BITS: [[u8; 4]; 15] = [
    [0; 4],
    [10, 5, 5, 5],
    [7, 6, 6, 6],
    [11, 5, 4, 4],
    [11, 4, 5, 4],
    [11, 4, 4, 5],
    [9, 5, 5, 5],
    [8, 6, 5, 5],
    [8, 5, 6, 5],
    [8, 5, 5, 6],
    [6, 6, 6, 6],
    [10, 10, 10, 10],
    [11, 9, 9, 9],
    [12, 8, 8, 8],
    [16, 4, 4, 4],
];
/// Mode code and its width, modes 1-14.
const BC6_CODE: [(u64, u32); 15] = [
    (0, 0),
    (0, 2),
    (1, 2),
    (2, 5),
    (6, 5),
    (10, 5),
    (14, 5),
    (18, 5),
    (22, 5),
    (26, 5),
    (30, 5),
    (3, 5),
    (7, 5),
    (11, 5),
    (15, 5),
];

/// A run of the public BC6H layout: `len` bits of channel `ch` (0-2; 3 is
/// the partition) of endpoint `ep`, from bit `first` up.
#[derive(Clone, Copy)]
struct Run {
    ch: u8,
    ep: u8,
    first: u8,
    len: u8,
}

const fn r(ch: u8, ep: u8, first: u8, len: u8) -> Run {
    Run { ch, ep, first, len }
}

const R: u8 = 0;
const G: u8 = 1;
const B: u8 = 2;
const D: Run = r(3, 0, 0, 5);

/// The header after the mode bits, per mode 1-14. Modes 13 and 14 write the
/// high base bits in ascending order (what the console's packer does).
#[rustfmt::skip]
const BC6_LAYOUT: [&[Run]; 15] = [
    &[],
    &[
        r(G, 2, 4, 1), r(B, 2, 4, 1), r(B, 3, 4, 1), r(R, 0, 0, 10), r(G, 0, 0, 10), r(B, 0, 0, 10),
        r(R, 1, 0, 5), r(G, 3, 4, 1), r(G, 2, 0, 4), r(G, 1, 0, 5), r(B, 3, 0, 1), r(G, 3, 0, 4),
        r(B, 1, 0, 5), r(B, 3, 1, 1), r(B, 2, 0, 4), r(R, 2, 0, 5), r(B, 3, 2, 1), r(R, 3, 0, 5),
        r(B, 3, 3, 1), D,
    ],
    &[
        r(G, 2, 5, 1), r(G, 3, 4, 1), r(G, 3, 5, 1), r(R, 0, 0, 7), r(B, 3, 0, 1), r(B, 3, 1, 1),
        r(B, 2, 4, 1), r(G, 0, 0, 7), r(B, 2, 5, 1), r(B, 3, 2, 1), r(G, 2, 4, 1), r(B, 0, 0, 7),
        r(B, 3, 3, 1), r(B, 3, 5, 1), r(B, 3, 4, 1), r(R, 1, 0, 6), r(G, 2, 0, 4), r(G, 1, 0, 6),
        r(G, 3, 0, 4), r(B, 1, 0, 6), r(B, 2, 0, 4), r(R, 2, 0, 6), r(R, 3, 0, 6), D,
    ],
    &[
        r(R, 0, 0, 10), r(G, 0, 0, 10), r(B, 0, 0, 10), r(R, 1, 0, 5), r(R, 0, 10, 1), r(G, 2, 0, 4),
        r(G, 1, 0, 4), r(G, 0, 10, 1), r(B, 3, 0, 1), r(G, 3, 0, 4), r(B, 1, 0, 4), r(B, 0, 10, 1),
        r(B, 3, 1, 1), r(B, 2, 0, 4), r(R, 2, 0, 5), r(B, 3, 2, 1), r(R, 3, 0, 5), r(B, 3, 3, 1), D,
    ],
    &[
        r(R, 0, 0, 10), r(G, 0, 0, 10), r(B, 0, 0, 10), r(R, 1, 0, 4), r(R, 0, 10, 1), r(G, 3, 4, 1),
        r(G, 2, 0, 4), r(G, 1, 0, 5), r(G, 0, 10, 1), r(G, 3, 0, 4), r(B, 1, 0, 4), r(B, 0, 10, 1),
        r(B, 3, 1, 1), r(B, 2, 0, 4), r(R, 2, 0, 4), r(B, 3, 0, 1), r(B, 3, 2, 1), r(R, 3, 0, 4),
        r(G, 2, 4, 1), r(B, 3, 3, 1), D,
    ],
    &[
        r(R, 0, 0, 10), r(G, 0, 0, 10), r(B, 0, 0, 10), r(R, 1, 0, 4), r(R, 0, 10, 1), r(B, 2, 4, 1),
        r(G, 2, 0, 4), r(G, 1, 0, 4), r(G, 0, 10, 1), r(B, 3, 0, 1), r(G, 3, 0, 4), r(B, 1, 0, 5),
        r(B, 0, 10, 1), r(B, 2, 0, 4), r(R, 2, 0, 4), r(B, 3, 1, 1), r(B, 3, 2, 1), r(R, 3, 0, 4),
        r(B, 3, 4, 1), r(B, 3, 3, 1), D,
    ],
    &[
        r(R, 0, 0, 9), r(B, 2, 4, 1), r(G, 0, 0, 9), r(G, 2, 4, 1), r(B, 0, 0, 9), r(B, 3, 4, 1),
        r(R, 1, 0, 5), r(G, 3, 4, 1), r(G, 2, 0, 4), r(G, 1, 0, 5), r(B, 3, 0, 1), r(G, 3, 0, 4),
        r(B, 1, 0, 5), r(B, 3, 1, 1), r(B, 2, 0, 4), r(R, 2, 0, 5), r(B, 3, 2, 1), r(R, 3, 0, 5),
        r(B, 3, 3, 1), D,
    ],
    &[
        r(R, 0, 0, 8), r(G, 3, 4, 1), r(B, 2, 4, 1), r(G, 0, 0, 8), r(B, 3, 2, 1), r(G, 2, 4, 1),
        r(B, 0, 0, 8), r(B, 3, 3, 1), r(B, 3, 4, 1), r(R, 1, 0, 6), r(G, 2, 0, 4), r(G, 1, 0, 5),
        r(B, 3, 0, 1), r(G, 3, 0, 4), r(B, 1, 0, 5), r(B, 3, 1, 1), r(B, 2, 0, 4), r(R, 2, 0, 6),
        r(R, 3, 0, 6), D,
    ],
    &[
        r(R, 0, 0, 8), r(B, 3, 0, 1), r(B, 2, 4, 1), r(G, 0, 0, 8), r(G, 2, 5, 1), r(G, 2, 4, 1),
        r(B, 0, 0, 8), r(G, 3, 5, 1), r(B, 3, 4, 1), r(R, 1, 0, 5), r(G, 3, 4, 1), r(G, 2, 0, 4),
        r(G, 1, 0, 6), r(G, 3, 0, 4), r(B, 1, 0, 5), r(B, 3, 1, 1), r(B, 2, 0, 4), r(R, 2, 0, 5),
        r(B, 3, 2, 1), r(R, 3, 0, 5), r(B, 3, 3, 1), D,
    ],
    &[
        r(R, 0, 0, 8), r(B, 3, 1, 1), r(B, 2, 4, 1), r(G, 0, 0, 8), r(B, 2, 5, 1), r(G, 2, 4, 1),
        r(B, 0, 0, 8), r(B, 3, 5, 1), r(B, 3, 4, 1), r(R, 1, 0, 5), r(G, 3, 4, 1), r(G, 2, 0, 4),
        r(G, 1, 0, 5), r(B, 3, 0, 1), r(G, 3, 0, 4), r(B, 1, 0, 6), r(B, 2, 0, 4), r(R, 2, 0, 5),
        r(B, 3, 2, 1), r(R, 3, 0, 5), r(B, 3, 3, 1), D,
    ],
    &[
        r(R, 0, 0, 6), r(G, 3, 4, 1), r(B, 3, 0, 1), r(B, 3, 1, 1), r(B, 2, 4, 1), r(G, 0, 0, 6),
        r(G, 2, 5, 1), r(B, 2, 5, 1), r(B, 3, 2, 1), r(G, 2, 4, 1), r(B, 0, 0, 6), r(G, 3, 5, 1),
        r(B, 3, 3, 1), r(B, 3, 5, 1), r(B, 3, 4, 1), r(R, 1, 0, 6), r(G, 2, 0, 4), r(G, 1, 0, 6),
        r(G, 3, 0, 4), r(B, 1, 0, 6), r(B, 2, 0, 4), r(R, 2, 0, 6), r(R, 3, 0, 6), D,
    ],
    &[r(R, 0, 0, 10), r(G, 0, 0, 10), r(B, 0, 0, 10), r(R, 1, 0, 10), r(G, 1, 0, 10), r(B, 1, 0, 10)],
    &[
        r(R, 0, 0, 10), r(G, 0, 0, 10), r(B, 0, 0, 10), r(R, 1, 0, 9), r(R, 0, 10, 1), r(G, 1, 0, 9),
        r(G, 0, 10, 1), r(B, 1, 0, 9), r(B, 0, 10, 1),
    ],
    &[
        r(R, 0, 0, 10), r(G, 0, 0, 10), r(B, 0, 0, 10), r(R, 1, 0, 8), r(R, 0, 10, 2), r(G, 1, 0, 8),
        r(G, 0, 10, 2), r(B, 1, 0, 8), r(B, 0, 10, 2),
    ],
    &[
        r(R, 0, 0, 10), r(G, 0, 0, 10), r(B, 0, 0, 10), r(R, 1, 0, 4), r(R, 0, 10, 6), r(G, 1, 0, 4),
        r(G, 0, 10, 6), r(B, 1, 0, 4), r(B, 0, 10, 6),
    ],
];

fn bc6_index_bits(mode: u8) -> u8 {
    match mode {
        1..=10 => 3,
        11..=14 => 4,
        _ => 0,
    }
}

fn bc6<'a>(
    records: impl Iterator<Item = &'a [u8]>,
    out: impl Iterator<Item = &'a mut [u8]>,
    dictionary: &[(Bc6Ep, Bc6Ix)],
) -> Result<(), Error> {
    with_history(&BC6_HISTORY, |history| {
        bc6_with(records, out, dictionary, history)
    })
}

fn bc6_with<'a>(
    records: impl Iterator<Item = &'a [u8]>,
    out: impl Iterator<Item = &'a mut [u8]>,
    dictionary: &[(Bc6Ep, Bc6Ix)],
    history: &mut [(Bc6Ep, Bc6Ix)],
) -> Result<(), Error> {
    let zero = (
        Bc6Ep::default(),
        Bc6Ix {
            mode: 11,
            ..Default::default()
        },
    );
    let z = |v: u16| (v >> 1) ^ (v & 1).wrapping_neg();
    let wide = |a: u8, b: u8| {
        (0..8).fold(0u16, |acc, k| {
            acc | u16::from(a >> k & 1) << (2 * k) | u16::from(b >> k & 1) << (2 * k + 1)
        })
    };
    for (i, (s, block)) in records.zip(out).enumerate() {
        let (ep_ref, ix_ref) = references(s, true);
        let mode = s[30].wrapping_add(1);
        if !(1..=14).contains(&mode) {
            return Err(Error("BC6H mode out of range"));
        }
        let two = mode < 11;
        let shift = BC6_BITS[usize::from(mode)].map(|b| 16 - u32::from(b));
        let e0 = [wide(s[4], s[5]), wide(s[6], s[7]), wide(s[8], s[9])].map(z);
        let e1 = [wide(s[10], s[11]), wide(s[12], s[13]), wide(s[14], s[15])].map(z);
        let (e2, e3) = if two {
            (
                [s[16], s[18], s[20]].map(|v| z(v.into())),
                [s[17], s[19], s[21]].map(|v| z(v.into())),
            )
        } else {
            (e0, e1)
        };
        let r = &pick(i, ep_ref, &history, dictionary, &zero).0;
        let mut ep = Bc6Ep::default();
        // Endpoint 0 at the base precision, the others per channel; the
        // reference is cut by the mask after the sum.
        let mask = |sh: u32| 0xffffu16 << sh;
        for ((e, &r), res) in ep.e[0].iter_mut().zip(&r.e[0]).zip(e0) {
            *e = r.wrapping_add(res << shift[0]) & mask(shift[0]);
        }
        for (k, res) in [e1, e2, e3]
            .iter()
            .enumerate()
            .take(if two { 3 } else { 1 })
        {
            for c in 0..3 {
                ep.e[k + 1][c] =
                    r.e[k + 1][c].wrapping_add(res[c] << shift[1 + c]) & mask(shift[1 + c]);
            }
        }
        if !two {
            for c in 0..3 {
                ep.e[2][c] = (ep.e[0][c] >> shift[0]) << shift[1];
            }
            ep.e[3] = ep.e[1];
        }
        let rx = &pick(i, ix_ref, &history, dictionary, &zero).1;
        let bits = bc6_index_bits(mode);
        let mut ix = Bc6Ix {
            mode,
            ..Default::default()
        };
        for k in 0..8 {
            for (h, v) in nibbles(s[22 + k], k < 6).into_iter().enumerate() {
                let p = 2 * k + h;
                ix.ix[p] = add_index(v, bits, rx.ix[p], bc6_index_bits(rx.mode));
            }
        }
        history[i % HISTORY] = (ep, ix);
        // Fields: the working value has its top bit flipped.
        let field = |k: usize, c: usize| {
            let sh = if k == 0 { shift[0] } else { shift[1 + c] };
            u64::from((ep.e[k][c] ^ 0x8000) >> sh)
        };
        let mut w = Bits::default();
        let (code, n) = BC6_CODE[usize::from(mode)];
        w.put(code, n);
        let part = s[31] & 31;
        for run in BC6_LAYOUT[usize::from(mode)] {
            if run.ch == 3 {
                w.put(part.into(), 5);
            } else {
                w.put(
                    field(run.ep.into(), run.ch.into()) >> run.first,
                    run.len.into(),
                );
            }
        }
        let anchor = if two { ANCHOR2[usize::from(part)] } else { 0 };
        for (p, &v) in ix.ix.iter().enumerate() {
            let short = p == 0 || p == usize::from(anchor);
            let v = (v as u16).wrapping_add(1 << (bits - 1));
            w.put(v.into(), u32::from(bits) - u32::from(short));
        }
        block.copy_from_slice(&w.v.to_le_bytes());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "requires externally supplied format tables; not distributed"]
    fn the_shipped_tables_parse() {
        assert!(super::Tables::builtin().is_ok());
    }

    use super::*;

    /// Tables we made: uniform models, identity ranks, a BC7 code per mode,
    /// empty dictionaries.
    fn tables() -> Vec<u8> {
        let mut t = Vec::new();
        for m in 0..MODELS {
            let g = m / 16;
            for b in 0..BUCKETS {
                let f: u16 = if b < g + 2 { 1 << (15 - g) } else { 0 };
                t.extend_from_slice(&f.to_le_bytes());
            }
        }
        t.extend((0..=255u8).map(|v| v & 0x77)); // rank1 (unused by the tests beyond 2-bit fields)
        t.extend(0..64u8); // rank3a
        t.extend(0..=255u8); // rank3c
        t.extend((0..64u8).map(|v| (v & 7) | (v >> 3) << 4)); // rank4: low 3 bits, next 3 bits
        t.extend(0..64u8); // rank5
        for code in 0..512u16 {
            // Code c: mode 6 (one subset), the only one the tests use.
            let ctrl: u16 = if code == 0 { 0x46 } else { 0 };
            t.extend_from_slice(&ctrl.to_le_bytes());
        }
        t.resize(TABLES_SIZE, 0);
        t
    }

    /// A lane's symbols as one fragment: uniform model, rANS from 2^24, no
    /// reset, so the lane keeps 2^24 when it ends.
    fn fragment(width: u8, symbols: &[u8]) -> Vec<u8> {
        let f = 1u32 << (15 - width);
        let mut x = LOW;
        let mut bytes = Vec::new();
        for &s in symbols.iter().rev() {
            let (freq, start) = if s == 0 {
                (f - 1, 1)
            } else {
                (f, u32::from(s) * f)
            };
            while x >= (freq << 16) {
                bytes.push(x as u8);
                x >>= 8;
            }
            x = ((x / freq) << 16) + x % freq + start;
        }
        bytes.extend_from_slice(&x.to_le_bytes());
        bytes.reverse();
        let mut out = vec![0];
        if bytes.len() > 256 {
            out[0] |= 0x20;
            let n = bytes.len() - 257;
            out.extend_from_slice(&[n as u8, (n >> 8) as u8]);
        } else {
            out.push((bytes.len() - 1) as u8);
        }
        out.extend(bytes);
        out
    }

    /// Interleaves per-lane fragments in the order the decoder takes bytes.
    fn stream(t: &Tables, widths: &[u8], per: usize, records: &[Vec<u8>]) -> Vec<u8> {
        let stride = widths.len() * per;
        let mut queues: Vec<std::collections::VecDeque<u8>> = (0..widths.len())
            .map(|j| {
                let syms: Vec<u8> = records
                    .iter()
                    .flat_map(|r| r[j * per..j * per + per].to_vec())
                    .collect();
                fragment(widths[j], &syms).into()
            })
            .collect();
        let mut out = Vec::new();
        let mut check = vec![0; records.len() * stride];
        let fetch = |j: usize| {
            let b = queues[j]
                .pop_front()
                .expect("a lane read past its fragment");
            out.push(b);
            Some(b)
        };
        lanes(t, widths, per, records.len(), fetch, &mut check).unwrap();
        assert_eq!(check, records.concat());
        out
    }

    const BC4_LANES: [u8; 12] = [7, 7, 7, 7, 5, 5, 5, 5, 5, 5, 5, 5];

    fn zigzag(v: i32) -> u8 {
        if v >= 0 {
            (2 * v) as u8
        } else {
            (-2 * v - 1) as u8
        }
    }

    #[test]
    fn finished_lanes_leave_the_remaining_payload_for_their_peers() {
        // One zero symbol per BC4 lane, using the uniform 6-bit alphabet.
        // Symbol 0 has frequency 1023 and starts at 1. Inverting the rANS
        // step from 2^24 gives the four big-endian payload bytes below.
        let state = ((LOW / 1023) << 16) + (LOW % 1023) + 1;
        let mut src = Vec::new();
        // The feeder serves eight lanes per round. These fragments request
        // a byte on every round, so lanes 0..8 finish before 8..12 start.
        for batch in [0..8, 8..12] {
            src.extend(batch.clone().map(|lane| if lane < 4 { 0x90 } else { 0x10 }));
            src.extend(std::iter::repeat_n(3, batch.len()));
            for byte in state.to_be_bytes() {
                src.extend(std::iter::repeat_n(byte, batch.len()));
            }
        }
        let mut dst = [0xff; 8];
        decode(4, &src, &mut dst, &Tables::parse(&tables()).unwrap()).unwrap();
        assert_eq!(dst, [128, 128, 0, 0, 0, 0, 0, 0]);
    }

    #[test]
    #[ignore = "requires externally supplied format tables; not distributed"]
    fn a_last_symbol_can_precede_its_final_payload_bytes() {
        // Lane 0 produces 0 and 31 in one fragment and retains the two
        // trailing zero bytes that refill its state to LOW. Lane 1 produces
        // its two zeros in separate fragments. If lane 0 stops as soon as
        // it emits 31, lane 1 takes the second zero as its fragment length.
        let src = [
            0x1c, 0x10, 5, 3, 1, 0x20, 0x3c, 4, 0x0c, 0, 0x28, 5, 0, 0x10, 0, 3, 0x20, 4, 0, 5,
        ];
        let tables = Tables::builtin().unwrap();
        let mut bytes = src.into_iter();
        let mut got = [0; 4];
        lanes(&tables, &[4, 4], 1, 2, |_| bytes.next(), &mut got).unwrap();
        assert_eq!(got, [0, 0, 31, 0]);
        assert_eq!(bytes.next(), None);
    }

    #[test]
    fn bc4_blocks_with_and_without_references() {
        let t = Tables::parse(&tables()).unwrap();
        // Block 0: endpoints 10, -3 (+128 stored), indices p -> p & 7.
        let mut b0 = vec![0, 0, zigzag(10), zigzag(-3)];
        b0.extend((0..8).map(|k| ((2 * k) & 7) | ((2 * k + 1) & 7) << 3));
        // Block 1 refers to block 0 for both: residual endpoints +1, +1; indices +1.
        let mut b1 = vec![0, 1, zigzag(1), zigzag(1)];
        b1.extend((0..8).map(|_| 1 | 1 << 3));
        let src = stream(&t, &BC4_LANES, 1, &[b0, b1]);
        let mut dst = [0u8; 16];
        decode(4, &src, &mut dst, &t).unwrap();
        let block = |e0: u8, e1: u8, ix: &dyn Fn(usize) -> usize| {
            let bits = (0..16).fold(0u64, |a, p| a | BC4_CODE[ix(p)] << (16 + 3 * p));
            (u64::from(e0) | u64::from(e1) << 8 | bits).to_le_bytes()
        };
        assert_eq!(dst[..8], block(138, 125, &|p| p & 7));
        assert_eq!(dst[8..], block(139, 126, &|p| (p + 1) & 7));
    }

    #[test]
    #[ignore = "requires externally supplied format tables; not distributed"]
    fn unflushed_fragments_can_split_a_refill() {
        // Both lanes decode 31 at state 0x0100ffff, leaving 0x100.
        // They need two bytes to reach 0x0100fffe and decode 30. Lane 0
        // takes the first byte before its fragment boundary and drains for
        // a clock. Lane 1 takes both bytes after its boundary. The different
        // boundaries make an early header request change the byte order.
        let src = [
            0x0c, 0x0c, 4, 3, 1, 1, 0, 0, 255, 255, 255, 255, 255, 0x1d, 0x1d, 1, 0, 255, 254, 254,
        ];
        let mut bytes = src.into_iter();
        let mut got = [0; 4];
        let tables = Tables::builtin().unwrap();
        lanes(&tables, &[4, 4], 1, 2, |_| bytes.next(), &mut got).unwrap();
        assert_eq!(got, [31, 31, 30, 30]);
        assert_eq!(bytes.next(), None);
    }

    #[test]
    fn lanes_take_bytes_in_schedule_order_and_long_fragments() {
        let t = Tables::parse(&tables()).unwrap();
        // Many blocks: long fragments (over 256 payload bytes) on the wide lanes.
        let records: Vec<Vec<u8>> = (0..400u32)
            .map(|i| {
                let mut r = vec![0, 0, (i * 7) as u8, (i * 13) as u8];
                r.extend((0..8).map(|k| ((i + k) * 5 % 64) as u8));
                r
            })
            .collect();
        let src = stream(&t, &BC4_LANES, 1, &records);
        let mut got = vec![0u8; records.len() * 12];
        let mut next = src.iter().copied();
        lanes(&t, &BC4_LANES, 1, records.len(), |_| next.next(), &mut got).unwrap();
        assert_eq!(got, records.concat());
    }

    #[test]
    fn bc7_mode6_block() {
        let t = Tables::parse(&tables()).unwrap();
        // Control code 0 -> mode 6; endpoints R 8 bits (p-bit low), G B A 7 bits.
        let mut s = vec![0u8; 32];
        s[4] = zigzag(0x55); // R0 = 0x55: field 0x2a, p-bit 1
        s[5] = zigzag(-1); // R1 = 0xff (8 bits)
        s[6] = zigzag(3);
        s[10] = zigzag(0x7f >> 1);
        let src = stream(
            &t,
            &[3, 3, 7, 7, 7, 7, 7, 6, 6, 4, 5, 7, 7, 7, 7, 4],
            2,
            &[s],
        );
        let mut dst = [0u8; 16];
        decode(7, &src, &mut dst, &t).unwrap();
        let mut w = Bits::default();
        w.put(1 << 6, 7);
        for (v, n) in [
            (0x2a, 7),
            (0x7f, 7),
            (3, 7),
            (0, 7),
            (0, 7),
            (0, 7),
            (0x3f, 7),
            (0, 7),
        ] {
            w.put(v, n);
        }
        w.put(1, 1);
        w.put(1, 1);
        assert_eq!(dst, w.v.to_le_bytes());
    }

    #[test]
    fn bc7_rotation_applies_only_to_modes_4_and_5() {
        const BC7_WIDTHS: [u8; 16] = [3, 3, 7, 7, 7, 7, 7, 6, 6, 4, 5, 7, 7, 7, 7, 4];
        const CTRL7_OFFSET: usize = MODELS * BUCKETS * 2 + 256 + 64 + 256 + 64 + 64;
        let tables_for = |ctrl: u16| {
            let mut raw = tables();
            raw[CTRL7_OFFSET..CTRL7_OFFSET + 2].copy_from_slice(&ctrl.to_le_bytes());
            let t = Tables::parse(&raw).unwrap();
            assert_eq!(t.ctrl7[0], ctrl);
            t
        };

        let mut record = vec![0u8; 32];
        for (i, &val) in [11, 23, 5, 19, 13, 29, 7, 17, 3, 25, 9, 21, 15, 31, 1, 12]
            .iter()
            .enumerate()
        {
            record[4 + i] = zigzag(val);
        }
        record[20] = zigzag(6);
        record[21] = zigzag(14);

        // Modes without a BC7 rotation field must ignore ctrl bits 4:3 instead of
        // panicking on shift overflow (modes 0/1/3 with rot=1) or corrupting channels.
        for (mode, subsets) in [(0u16, 3u16), (1, 2), (2, 3), (3, 2), (6, 1), (7, 2)] {
            let base_ctrl = (subsets << 6) | mode;
            let base_tables = tables_for(base_ctrl);
            let base_src = stream(&base_tables, &BC7_WIDTHS, 2, std::slice::from_ref(&record));
            let mut want = [0u8; 16];
            decode(7, &base_src, &mut want, &base_tables).unwrap();

            for rot in 1..=3u16 {
                let ctrl = base_ctrl | (rot << 3);
                let t = tables_for(ctrl);
                let src = stream(&t, &BC7_WIDTHS, 2, std::slice::from_ref(&record));
                let mut got = [0u8; 16];
                decode(7, &src, &mut got, &t).unwrap();
                assert_eq!(got, want, "mode {mode} rot {rot}");
                assert_eq!(
                    bc7_precision(ctrl),
                    bc7_precision(base_ctrl),
                    "mode {mode} rot {rot}"
                );
            }
        }

        // Modes 4 and 5 do have a 2-bit rotation field: rotation swaps alpha with channel rot-1.
        for (mode, base_bits) in [(4u16, [5u8, 5, 5, 6]), (5u16, [7u8, 7, 7, 8])] {
            for rot in 1..=3usize {
                let ctrl = (1 << 6) | ((rot as u16) << 3) | mode;
                let mut expected_prec = base_bits;
                expected_prec.swap(3, rot - 1);
                assert_eq!(bc7_precision(ctrl), expected_prec, "mode {mode} rot {rot}");
            }

            // Decode mode 4/5 with rot=1 (swap R and A) and check the packed BC7 block.
            let ctrl = (1 << 6) | (1 << 3) | mode;
            let t = tables_for(ctrl);
            let mut s = vec![0u8; 32];
            s[4] = zigzag(0x21); // stored R0 (holds alpha precision after rot=1)
            s[5] = zigzag(0x12); // stored R1
            s[6] = zigzag(0x05); // stored G0
            s[7] = zigzag(0x06); // stored G1
            s[8] = zigzag(0x09); // stored B0
            s[9] = zigzag(0x0a); // stored B1
            s[10] = zigzag(0x0d); // stored A0 (holds color precision after rot=1)
            s[11] = zigzag(0x0e); // stored A1
            let src = stream(&t, &BC7_WIDTHS, 2, &[s]);
            let mut dst = [0u8; 16];
            decode(7, &src, &mut dst, &t).unwrap();

            let color_bits = u32::from(base_bits[0]);
            let alpha_bits = u32::from(base_bits[3]);
            let mut w = Bits::default();
            w.put(1 << mode, u32::from(mode) + 1);
            w.put(1, 2); // rotation = 1
            if mode == 4 {
                w.put(0, 1); // indexSelectionBit = 0
            }
            // Endpoint order after rot=1 swaps indices 3 and 0: [3 (R), 1 (G), 2 (B), 0 (A)].
            for (v, n) in [
                (0x0d, color_bits),
                (0x0e, color_bits),
                (0x05, color_bits),
                (0x06, color_bits),
                (0x09, color_bits),
                (0x0a, color_bits),
                (0x21, alpha_bits),
                (0x12, alpha_bits),
            ] {
                w.put(v, n);
            }
            assert_eq!(dst, w.v.to_le_bytes(), "mode {mode} rot 1");
        }
    }

    #[test]
    fn malformed_input_is_an_error() {
        let t = Tables::parse(&tables()).unwrap();
        let records: Vec<Vec<u8>> = (0..64u8)
            .map(|i| vec![0, 0, i, i, 1, 2, 3, 4, 5, 6, 7, 8])
            .collect();
        let src = stream(&t, &BC4_LANES, 1, &records);
        let mut dst = vec![0u8; 64 * 8];
        decode(4, &src, &mut dst, &t).unwrap();
        // Truncated.
        assert!(decode(4, &src[..src.len() / 2], &mut dst, &t).is_err());
        // Headers promising more payload than the stream holds. (Other corrupt
        // headers decode to garbage: the format has no redundancy.)
        let headers = [[0x30; 8], [0xff; 8]].concat();
        assert!(decode(4, &headers, &mut dst[..8], &t).is_err());
        assert!(decode(4, &[], &mut dst, &t).is_err());
        // Destination not a whole number of blocks, empty, more blocks than coded.
        assert!(decode(4, &src, &mut dst[..12], &t).is_err());
        assert!(decode(4, &src, &mut [], &t).is_err());
        assert!(decode(4, &src, &mut vec![0u8; 65 * 8], &t).is_err());
        // Unsupported formats, bad tables.
        assert!(decode(2, &src, &mut dst, &t).is_err());
        assert!(Tables::parse(&[0; 16]).is_err());
        let mut no_tiling = tables();
        no_tiling[0] = 1;
        assert!(Tables::parse(&no_tiling).is_err());
    }

    #[test]
    fn noise_never_panics() {
        let t = Tables::parse(&tables()).unwrap();
        let mut seed = 0x2545_f491_4f6c_dd1du64;
        for round in 0..300 {
            let len = round * 7 % 900;
            let src: Vec<u8> = (0..len)
                .map(|_| {
                    seed ^= seed << 13;
                    seed ^= seed >> 7;
                    seed ^= seed << 17;
                    seed as u8
                })
                .collect();
            for bc in [1, 3, 4, 5, 6, 7] {
                let mut dst = vec![0u8; 16 * (1 + round % 40)];
                let _ = decode(bc, &src, &mut dst, &t);
            }
        }
    }

    /// The window table finds the bucket a scan of the starts finds, for
    /// every slot of every model, in the shipped tables and in ours (whose
    /// buckets are wide) and in tables whose buckets are one slot wide.
    #[test]
    #[ignore = "requires externally supplied format tables; not distributed"]
    fn bucket_lookup_matches_a_scan_of_the_starts() {
        let mut narrow = tables();
        for m in 0..MODELS {
            // Buckets 1.. of one slot each where they fit; bucket 0 takes the rest.
            let used = m / 16 + 2;
            let rest = (1u32 << 16) - (1..used).map(|b| 1u32 << (b - 1)).sum::<u32>();
            for b in 0..used {
                let f = if b == 0 { rest } else { 1 };
                narrow[(m * BUCKETS + b) * 2..][..2].copy_from_slice(&(f as u16).to_le_bytes());
            }
        }
        for t in [
            Tables::builtin().unwrap(),
            Tables::parse(&tables()).unwrap(),
            Tables::parse(&narrow).unwrap(),
        ] {
            for model in 0..MODELS as u8 {
                let start = &t.start[usize::from(model)];
                for slot in 0..1u32 << 16 {
                    let scan = start[1..].iter().filter(|&&s| s <= slot).count();
                    assert_eq!(
                        bucket_of(&t, model, slot),
                        scan,
                        "model {model} slot {slot}"
                    );
                }
            }
        }
    }

    /// One rANS decode as first written: scan for the bucket, divide for the
    /// symbol, rebuild its frequency and start from the symbol.
    fn reference_decode(t: &Tables, model: u8, x: u32) -> (u8, u32) {
        let (freq, start) = (&t.freq[usize::from(model)], &t.start[usize::from(model)]);
        let slot = x & 0xffff;
        let b = start[1..BUCKETS].iter().filter(|&&s| s <= slot).count();
        let sym = match b {
            0 => 0,
            1 => 1,
            _ => (1u32 << (b - 1)) + (slot - start[b]) / freq[b],
        } as u8;
        let (f, c) = if sym == 0 {
            (freq[0] - 1, 1)
        } else {
            let k = (8 - sym.leading_zeros()) as usize;
            let f = freq[k];
            (
                f,
                ((u32::from(sym) - (1 << (k - 1))) * f + start[k]) & 0xffff,
            )
        };
        (
            sym,
            (x >> 16).wrapping_mul(f).wrapping_sub(c).wrapping_add(slot),
        )
    }

    /// A payload step decodes the symbol and state the first version did, for
    /// every model and slot of the shipped tables and ours, at assorted states.
    #[test]
    #[ignore = "requires externally supplied format tables; not distributed"]
    fn payload_step_matches_the_reference_decode() {
        for t in [
            Tables::builtin().unwrap(),
            Tables::parse(&tables()).unwrap(),
        ] {
            for model in 0..MODELS as u8 {
                for high in [0x100u32, 0x1234, 0xffff] {
                    for slot in 0..1u32 << 16 {
                        let x = high << 16 | slot;
                        if x <= LOW {
                            continue;
                        }
                        let mut lane = Lane {
                            phase: 3,
                            model,
                            x,
                            left: 1,
                            ..Default::default()
                        };
                        lane.step(&t);
                        let (sym, next) = reference_decode(&t, model, x);
                        assert_eq!(
                            (lane.out, lane.x),
                            (Some(sym), next),
                            "model {model} x {x:#x}"
                        );
                    }
                }
            }
        }
    }

    /// Pseudo-random records that fit each lane's alphabet; BC7 keeps control
    /// code 0 (mode 6), the only one the synthetic tables define.
    fn random_records(widths: &[u8], per: usize, blocks: usize, bc7: bool) -> Vec<Vec<u8>> {
        let mut seed = 0x9e37_79b9_7f4a_7c15u64;
        (0..blocks)
            .map(|_| {
                let mut r: Vec<u8> = (0..widths.len() * per)
                    .map(|k| {
                        seed ^= seed << 13;
                        seed ^= seed >> 7;
                        seed ^= seed << 17;
                        let alphabet = 1u32 << (widths[k / per] + 1);
                        (seed as u32 % alphabet) as u8
                    })
                    .collect();
                if bc7 {
                    r[30] = 0;
                    r[31] = 0;
                }
                r
            })
            .collect()
    }

    /// The fast paths decode exactly what one lane step at a time does, on
    /// every format's lane layout, with short and long fragments.
    #[test]
    fn every_layout_round_trips_through_the_lanes() {
        let t = Tables::parse(&tables()).unwrap();
        let layouts: [(&[u8], usize); 6] = [
            (&[7, 7, 4, 5, 4, 4, 5, 4, 7, 7, 7, 7], 1),
            (&[3, 3, 7, 5, 5, 5, 5, 4, 5, 4, 7, 7], 2),
            (&BC4_LANES, 1),
            (&[3, 3, 7, 7, 5, 5, 5, 5, 5, 5, 5, 5], 2),
            (&[3, 3, 7, 7, 7, 4, 4, 4, 5, 5, 5, 7, 7, 7, 7, 4], 2),
            (&[3, 3, 7, 7, 7, 7, 7, 6, 6, 4, 5, 7, 7, 7, 7, 4], 2),
        ];
        for (widths, per) in layouts {
            for blocks in [1, 2, 17, 300, 1000] {
                let records = random_records(widths, per, blocks, false);
                let src = stream(&t, widths, per, &records);
                let mut got = vec![0u8; records.concat().len()];
                let mut next = src.iter().copied();
                lanes(&t, widths, per, blocks, |_| next.next(), &mut got).unwrap();
                assert_eq!(got, records.concat(), "{widths:?} x{per}, {blocks} blocks");
                let slots = Slots::new(&t).unwrap();
                for simd in [false, true] {
                    let mut fast = vec![0; got.len()];
                    fast_lanes(&slots, simd, widths, per, &src, &mut fast).unwrap();
                    assert_eq!(fast, got, "{widths:?} x{per}, {blocks} blocks, simd {simd}");
                    // Truncated streams fail (or not) the same way, with the same symbols.
                    for len in [0, src.len() / 3, src.len() / 2, src.len() - 1] {
                        let input = &src[..len];
                        let mut next = input.iter().copied();
                        let mut want = vec![0; got.len()];
                        fast.fill(0);
                        let reference = lanes(&t, widths, per, blocks, |_| next.next(), &mut want);
                        let optimized = fast_lanes(&slots, simd, widths, per, input, &mut fast);
                        let at =
                            format!("{widths:?} x{per}, {blocks} blocks, {len} bytes, simd {simd}");
                        assert_eq!(optimized, reference, "{at}");
                        assert_eq!(fast, want, "{at}");
                    }
                }
            }
        }
    }

    fn xorshift(seed: &mut u64) -> u64 {
        *seed ^= *seed << 13;
        *seed ^= *seed >> 7;
        *seed ^= *seed << 17;
        *seed
    }

    /// Valid tables with pseudo-random contents: per model a style of bucket
    /// frequencies (tiny, mid or wide, so pages come out uniform and mixed),
    /// random ranks, control words (a few unused) and dictionaries.
    fn random_tables(mut seed: u64) -> Vec<u8> {
        let mut t = Vec::new();
        for m in 0..MODELS {
            let used = m / 16 + 2;
            let weight: u32 = (1..used).map(|b| 1u32 << (b - 1)).sum();
            let cap = match xorshift(&mut seed) % 3 {
                0 => 4,
                1 => 64,
                _ => 65535 / weight,
            };
            let mut f = [0u16; BUCKETS];
            let mut sum = 0u32;
            for (b, f) in f.iter_mut().enumerate().take(used).skip(1) {
                *f = (1 + xorshift(&mut seed) % u64::from(cap)) as u16;
                sum += u32::from(*f) << (b - 1);
            }
            f[0] = (65536 - sum) as u16;
            for v in f {
                t.extend_from_slice(&v.to_le_bytes());
            }
        }
        while t.len() < TABLES_SIZE {
            t.push(xorshift(&mut seed) as u8);
        }
        const CTRL7_OFFSET: usize = MODELS * BUCKETS * 2 + 256 + 64 + 256 + 64 + 64;
        for code in 0..512 {
            let ctrl = xorshift(&mut seed) as u16;
            let ctrl = if code % 61 == 7 { 0 } else { ctrl | 1 << 12 };
            t[CTRL7_OFFSET + 2 * code..][..2].copy_from_slice(&ctrl.to_le_bytes());
        }
        t
    }

    /// Tables whose buckets 1.. are one slot wide where they fit.
    fn narrow_tables() -> Vec<u8> {
        let mut narrow = tables();
        for m in 0..MODELS {
            let used = m / 16 + 2;
            let rest = (1u32 << 16) - (1..used).map(|b| 1u32 << (b - 1)).sum::<u32>();
            for b in 0..used {
                let f = if b == 0 { rest } else { 1 };
                narrow[(m * BUCKETS + b) * 2..][..2].copy_from_slice(&(f as u16).to_le_bytes());
            }
        }
        narrow
    }

    /// The slot table decodes what the bucket search decodes, for every
    /// model and slot, in uniform, narrow and random tables.
    #[test]
    fn slot_table_matches_the_bucket_decode() {
        let mut all = vec![tables(), narrow_tables()];
        all.extend((1..=4).map(|k| random_tables(0x5eed_0000 + k)));
        for raw in all {
            let t = Tables::parse(&raw).unwrap();
            let slots = Slots::new(&t).unwrap();
            for model in 0..MODELS as u8 {
                for high in [0x100u32, 0x1234, 0xffff] {
                    for slot in 0..1u32 << 16 {
                        let x = high << 16 | slot;
                        if x <= LOW {
                            continue;
                        }
                        let lane = Lane {
                            phase: 3,
                            model,
                            x,
                            left: 1,
                            ..Default::default()
                        };
                        let (mut a, mut b) = (lane, lane);
                        a.step(&t);
                        b.step_fast(&slots);
                        assert_eq!((a.out, a.x), (b.out, b.x), "model {model} x {x:#x}");
                    }
                }
            }
        }
    }

    #[test]
    fn mixed_first_page_preserves_the_unused_rans_slot() {
        let mut raw = tables();
        // Model 0 has two symbols. Symbol 0 owns the unused slot 0,
        // and symbol 1 covers the rest, starting inside the first page.
        raw[..4].copy_from_slice(&[1, 0, 255, 255]);
        let t = Tables::parse(&raw).unwrap();
        let slots = Slots::new(&t).unwrap();
        for slot in 0..=SLOT_PAGE_SIZE as u32 {
            let x = 0x1234_0000 | slot;
            assert_eq!(slots.decode(0, x), reference_decode(&t, 0, x));
        }
    }

    /// Every path of `decode` gives the reference's bytes and result.
    fn same_on_every_path(bc: u8, src: &[u8], blocks: usize, t: &Tables) -> bool {
        let size = if matches!(bc, 1 | 4) { 8 } else { 16 };
        let mut want = vec![0x5a; blocks * size];
        let reference = decode_with(Path::Old, bc, src, &mut want, t);
        for path in [Path::Scalar, Path::Simd] {
            let mut got = vec![0x5a; blocks * size];
            let fast = decode_with(path, bc, src, &mut got, t);
            assert_eq!(
                fast,
                reference,
                "BC{bc} {path:?} {blocks} blocks {} bytes",
                src.len()
            );
            assert!(
                got == want,
                "BC{bc} {path:?} {blocks} blocks {} bytes",
                src.len()
            );
        }
        reference.is_ok()
    }

    /// Noise through random tables: whatever the reference makes of it
    /// (blocks or an error), the fast paths make the same.
    #[test]
    fn fast_paths_match_the_reference_on_noise() {
        let mut seed = 0xfeed_beef_0bad_cafe_u64;
        let mut decoded = 0;
        for k in 0..6 {
            let t = Tables::parse(&random_tables(0x7ab1e5 + k)).unwrap();
            for round in 0..120 {
                let len = 64 + (xorshift(&mut seed) % 6000) as usize;
                let src: Vec<u8> = (0..len).map(|_| xorshift(&mut seed) as u8).collect();
                for bc in [1, 3, 4, 5, 6, 7] {
                    let blocks = 1 + (round * 7 + usize::from(bc)) % 48;
                    decoded += usize::from(same_on_every_path(bc, &src, blocks, &t));
                }
            }
        }
        // Noise must reach the block decoders, not only the error paths.
        assert!(decoded > 500, "{decoded} decoded");
    }

    /// Valid streams of every format, whole and cut short.
    #[test]
    fn fast_paths_match_the_reference_on_streams() {
        let t = Tables::parse(&tables()).unwrap();
        let layouts: [(u8, &[u8], usize); 6] = [
            (1, &[7, 7, 4, 5, 4, 4, 5, 4, 7, 7, 7, 7], 1),
            (3, &[3, 3, 7, 5, 5, 5, 5, 4, 5, 4, 7, 7], 2),
            (4, &BC4_LANES, 1),
            (5, &[3, 3, 7, 7, 5, 5, 5, 5, 5, 5, 5, 5], 2),
            (6, &[3, 3, 7, 7, 7, 4, 4, 4, 5, 5, 5, 7, 7, 7, 7, 4], 2),
            (7, &[3, 3, 7, 7, 7, 7, 7, 6, 6, 4, 5, 7, 7, 7, 7, 4], 2),
        ];
        for (bc, widths, per) in layouts {
            for blocks in [1, 3, 64, 700] {
                let mut records = random_records(widths, per, blocks, bc == 7);
                if bc == 6 {
                    // A BC6H mode in range.
                    for (i, r) in records.iter_mut().enumerate() {
                        r[30] = (i % 14) as u8;
                    }
                }
                let src = stream(&t, widths, per, &records);
                assert!(same_on_every_path(bc, &src, blocks, &t), "BC{bc} {blocks}");
                for len in [src.len() / 2, src.len() - 1] {
                    same_on_every_path(bc, &src[..len], blocks, &t);
                }
            }
        }
    }

    /// The packed BC1 and BC7 block decoders against the reference, on
    /// random records through random tables (every BC7 mode, rotation and
    /// subset count, unused control codes, random dictionaries).
    #[test]
    fn packed_blocks_match_the_reference_block_decoders() {
        for k in 0..4 {
            let t = Tables::parse(&random_tables(0xb10c_0000 + k)).unwrap();
            let records =
                random_records(&[7, 7, 4, 5, 4, 4, 5, 4, 7, 7, 7, 7], 1, 3000, false).concat();
            let mut want = vec![0u8; records.len() / 12 * 8];
            let mut got = want.clone();
            plain(
                records.chunks_exact(12),
                want.chunks_exact_mut(8),
                &t.bc1,
                &BC1,
                |s| bc1_residual(&t, s),
                bc1_pack,
            )
            .unwrap();
            bc1_blocks(records.chunks_exact(12), got.chunks_exact_mut(8), &t).unwrap();
            assert_eq!(got, want);

            #[cfg(target_arch = "x86_64")]
            {
                let mut records = random_records(
                    &[3, 3, 7, 7, 7, 7, 7, 6, 6, 4, 5, 7, 7, 7, 7, 4],
                    2,
                    4096,
                    false,
                )
                .concat();
                // Mostly used control codes, so runs get long before an error.
                for r in records.chunks_exact_mut(32) {
                    if t.ctrl7[usize::from(r[31] & 15) << 5 | usize::from(r[30] & 31)] == 0 {
                        r[30] ^= 1;
                    }
                }
                let mut want = vec![0; records.len() / 2];
                let reference = bc7(records.chunks_exact(32), want.chunks_exact_mut(16), &t);
                let controls: Vec<_> = t
                    .ctrl7
                    .iter()
                    .copied()
                    .map(bc7_fast::Control::new)
                    .collect();
                let dictionary: Vec<_> = t
                    .bc7
                    .iter()
                    .map(bc7_fast::History::from_dictionary)
                    .collect();
                for hw in [false, true] {
                    let mut got = vec![0; want.len()];
                    let fast = bc7_fast::decode(
                        records.as_chunks::<32>().0,
                        got.as_chunks_mut::<16>().0,
                        &controls,
                        &dictionary,
                        hw,
                    );
                    assert_eq!(fast, reference, "hw {hw}");
                    for (i, (a, b)) in got.chunks_exact(16).zip(want.chunks_exact(16)).enumerate() {
                        assert_eq!(a, b, "BC7 block {i}, hw {hw}");
                    }
                }
            }
        }
    }

    /// Decode throughput on synthetic streams (no game data):
    /// `cargo test --release -p victory-formats bcpack_throughput -- --ignored --nocapture`.
    #[test]
    #[ignore = "benchmark"]
    fn bcpack_throughput() {
        let t = Tables::parse(&tables()).unwrap();
        let cases: [(u8, &[u8], usize, usize); 3] = [
            (1, &[7, 7, 4, 5, 4, 4, 5, 4, 7, 7, 7, 7], 1, 8),
            (4, &BC4_LANES, 1, 8),
            (7, &[3, 3, 7, 7, 7, 7, 7, 6, 6, 4, 5, 7, 7, 7, 7, 4], 2, 16),
        ];
        for (bc, widths, per, block) in cases {
            // One fragment per lane holds at most 65792 bytes.
            let blocks = 1 << 14;
            let records = random_records(widths, per, blocks, bc == 7);
            let src = stream(&t, widths, per, &records);
            let mut dst = vec![0u8; blocks * block];
            for path in [Path::Old, Path::Scalar, Path::Simd] {
                decode_with(path, bc, &src, &mut dst, &t).unwrap();
                let runs = 40;
                let started = std::time::Instant::now();
                for _ in 0..runs {
                    decode_with(path, bc, std::hint::black_box(&src), &mut dst, &t).unwrap();
                }
                let secs = started.elapsed().as_secs_f64() / f64::from(runs);
                println!(
                    "BC{bc} {path:?}: {blocks} blocks, {:.1} MB out/s, {:.1} ns/block",
                    (blocks * block) as f64 / secs / 1e6,
                    secs * 1e9 / blocks as f64
                );
            }
        }
    }

    /// BC7 block packing alone (records already decoded), reference vs the
    /// packed decoder with PEXT by runs and by the instruction:
    /// `cargo test --release -p victory-formats bc7_block_throughput -- --ignored --nocapture`.
    #[cfg(target_arch = "x86_64")]
    #[test]
    #[ignore = "benchmark"]
    fn bc7_block_throughput() {
        let mut raw = random_tables(0xbe7c);
        // Only used control codes.
        const CTRL7_OFFSET: usize = MODELS * BUCKETS * 2 + 256 + 64 + 256 + 64 + 64;
        for code in 0..512 {
            raw[CTRL7_OFFSET + 2 * code] |= 1;
        }
        let t = Tables::parse(&raw).unwrap();
        let blocks = 1 << 15;
        let records = random_records(
            &[3, 3, 7, 7, 7, 7, 7, 6, 6, 4, 5, 7, 7, 7, 7, 4],
            2,
            blocks,
            false,
        )
        .concat();
        let controls: Vec<_> = t
            .ctrl7
            .iter()
            .copied()
            .map(bc7_fast::Control::new)
            .collect();
        let dictionary: Vec<_> = t
            .bc7
            .iter()
            .map(bc7_fast::History::from_dictionary)
            .collect();
        let mut dst = vec![0u8; blocks * 16];
        for round in 0..3 {
            for which in ["reference", "runs", "pext"] {
                let runs = 20;
                let started = std::time::Instant::now();
                for _ in 0..runs {
                    let records = std::hint::black_box(&records);
                    match which {
                        "reference" => bc7(records.chunks_exact(32), dst.chunks_exact_mut(16), &t),
                        hw => bc7_fast::decode(
                            records.as_chunks::<32>().0,
                            dst.as_chunks_mut::<16>().0,
                            &controls,
                            &dictionary,
                            hw == "pext",
                        ),
                    }
                    .unwrap();
                }
                let secs = started.elapsed().as_secs_f64() / f64::from(runs);
                println!(
                    "round {round} BC7 blocks {which}: {:.1} ns/block",
                    secs * 1e9 / blocks as f64
                );
            }
        }
    }
    /// Compares with reference outputs made outside the repository:
    /// `VICTORY_BCPACK_TABLES` (the table file) and `VICTORY_BCPACK_CASES`, a
    /// directory of `<name>.bc<n>` packed chunks with `<name>.out` beside them.
    #[test]
    #[ignore = "needs the format tables and reference chunks"]
    fn reference_chunks() {
        let tables = std::env::var_os("VICTORY_BCPACK_TABLES").expect("VICTORY_BCPACK_TABLES");
        let cases = std::env::var_os("VICTORY_BCPACK_CASES").expect("VICTORY_BCPACK_CASES");
        let t = Tables::parse(&std::fs::read(tables).unwrap()).unwrap();
        let mut n = 0;
        for entry in std::fs::read_dir(cases).unwrap() {
            let path = entry.unwrap().path();
            let Some(bc) = path
                .extension()
                .and_then(|e| e.to_str()?.strip_prefix("bc")?.parse().ok())
            else {
                continue;
            };
            let want = std::fs::read(path.with_extension("out")).unwrap();
            let mut got = vec![0u8; want.len()];
            decode(bc, &std::fs::read(&path).unwrap(), &mut got, &t).unwrap();
            assert!(got == want, "{}", path.display());
            n += 1;
        }
        assert!(n > 0);
    }

    /// A dictionary entry stands in for a block the decoder made: a set with
    /// 0 index bits holds no indices, and pixel 0 is the anchor (top bit clear).
    #[test]
    #[ignore = "requires externally supplied format tables; not distributed"]
    fn bc7_dictionary_indices_line_up() {
        let t = Tables::builtin().unwrap();
        for (k, (_, ix)) in t.bc7.iter().enumerate() {
            // Only the low `bits[0]` bits of a slot count (`add_index`).
            let pixel0 = ix.ix[0][0] & ((1 << ix.bits[0]) - 1);
            let anchor = 0..1 << (ix.bits[0] - 1);
            let ok = (ix.bits[1] != 0 || ix.ix[1] == [0; 16]) && anchor.contains(&pixel0);
            assert!(ok, "entry {k}: {:?}", ix.ix);
        }
    }

    /// beta17: independent fix. A BC7 dictionary entry's 32 index words are
    /// read in pixel order right after the two widths bytes: the first word
    /// is pixel 0 of set 0 and the last is pixel 15 of set 1.
    #[test]
    fn bc7_dictionary_reads_all_32_index_slots_in_order() {
        const ENTRY: usize = 2 + 48 + 2 + 64;
        let mut raw = tables();
        let first = TABLES_SIZE - DICTIONARY * ENTRY;
        let e = &mut raw[first..first + ENTRY];
        e[50] = 4; // widths: set 0 has 4 bits
        e[51] = 2; // set 1 has 2 bits
        for (k, w) in e[52..].chunks_exact_mut(2).enumerate() {
            w.copy_from_slice(&(100 + k as u16).to_le_bytes());
        }
        let ix = Tables::parse_with(&raw, true).unwrap().bc7[0].1;
        assert_eq!(ix.bits, [4, 2]);
        let want: Vec<i16> = (100..132).collect();
        assert_eq!(ix.ix.as_flattened(), &want[..]);
        // The old reading dropped pixel 0's word and shifted the rest by one.
        let old = Tables::parse_with(&raw, false).unwrap().bc7[0].1;
        assert_eq!(&old.ix.as_flattened()[..31], &want[1..]);
        assert_eq!(old.ix[1][15], 0);
        // The entry after it starts where 32 words end.
        let next = Tables::parse_with(&raw, true).unwrap().bc7[1].1;
        assert_eq!(next.ix.as_flattened(), &[0; 32][..]);
    }
}
