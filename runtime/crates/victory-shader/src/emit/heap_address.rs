//! Buffer descriptors picked from the resource heap by a computed index and
//! read only for their address (`VICTORY_HEAP_VIEW_ADDRESSES`).
//!
//! From trustno1-coder/VIctory-NVIDIA PR #1809 (3e6e1247, "Translate bindless
//! buffer address reads in ray-tracing shaders"): five compute programs of the
//! title (the shadow-ray tracer among them) load a buffer's four descriptor
//! dwords from a heap slot they compute and take only its address from
//! them, to walk the memory behind it (a ray-tracing structure); they were
//! refused with "a descriptor read only as data". The host keeps the title
//! address of the view in each heap slot (`victory-gpu`
//! `descriptor::host`, [`super::shader::SLOT_VIEW_ADDRESSES`]); the program
//! reads it from there.
//!
//! Exact where it applies: a GFX10 buffer descriptor holds the base address
//! in dword 0 and bits 0-15 of dword 1 (stride and swizzle above); the
//! program is taken only when nothing reads dwords 2 and 3 and every read of
//! dword 1 masks it with a literal of 16 bits or less, so all it sees is the
//! address, which the host table holds whole. Anything else stays refused.
//! Re-implemented on this tree (upstream also requires the 64-bit shift of
//! a 256-byte-unit address, which is one use of such an address, not a
//! condition of exactness).

use super::{Attr, Bin, Fields, Lower, Operand, Reg, RootType, Site, Tag, V, Why};

impl Lower<'_> {
    /// Whether the scalar load `inst` at `site` (`count` dwords into SGPRs
    /// from `code`) reads a buffer descriptor from a whole 32-byte entry of
    /// the resource heap, picked by a computed index, and the program uses
    /// only its address (see the module notes).
    pub(super) fn reads_heap_address(
        &self,
        inst: &crate::ir::Inst,
        site: Site,
        code: u8,
        count: u32,
    ) -> bool {
        if !super::super::heap_view_addresses() || !matches!(count, 2 | 4) {
            return false;
        }
        let Some(a) = self.scalar.get(&site) else {
            return false;
        };
        let heap = self
            .x
            .native
            .layout
            .get(a.param)
            .is_some_and(|p| p.root == RootType::ResourceHeap);
        if !heap || !a.offset.is_multiple_of(32) {
            return false;
        }
        // The computed index is a whole number of entries: the value an
        // `s_lshl_b32` by 5 or more makes.
        let Some(index) = a.dynamic else {
            return false;
        };
        let Some(&block) = self.def_block.get(&index) else {
            return false;
        };
        let whole = self.x.p.blocks[block].insts.iter().any(|i| {
            i.name() == "s_lshl_b32"
                && i.writes.iter().any(|w| w.1 == index)
                && matches!(&i.fields, Fields::Sop { src, .. }
                    if matches!(src.get(1), Some(Operand::Const(133..=159) | Operand::Literal(5..=31))))
        });
        if !whole {
            return false;
        }
        let (Some(_low), Some(high)) = (inst.write(Reg::S(code)), inst.write(Reg::S(code + 1)))
        else {
            return false;
        };
        let rest: Vec<_> = (2..count as u8)
            .filter_map(|k| inst.write(Reg::S(code + k)))
            .collect();
        let mut masked = false;
        for b in &self.x.p.blocks {
            // (A join of the high dword or the others with anything else:
            // what reaches the join is not known to be masked.)
            if b.phis
                .iter()
                .any(|p| p.args.iter().any(|v| *v == high || rest.contains(v)))
            {
                return false;
            }
            for i in &b.insts {
                if i.reads.iter().any(|r| rest.contains(&r.1)) {
                    return false;
                }
                if !i.reads.iter().any(|r| r.1 == high) {
                    continue;
                }
                let only_address = i.name() == "s_and_b32"
                    && matches!(&i.fields, Fields::Sop { src, .. }
                        if src.iter().any(|o| matches!(o, Operand::Literal(1..=0xffff))));
                if !only_address {
                    return false;
                }
                masked = true;
            }
        }
        masked
    }

    /// The address dwords (low, high) of the view in the heap slot the load
    /// at `site` reads, from the host's table ([`super::super::SLOT_VIEW_ADDRESSES`]:
    /// a 64-bit slot count, an address per slot, a zero entry for any index
    /// past them).
    pub(super) fn heap_view_address(&mut self, site: Site) -> Result<(V, V), Why> {
        let slot = self.heap_index(site, 0, false)?;
        let c = self.cur;
        let h = self.s.root_srv_handle(super::super::SLOT_VIEW_ADDRESSES);
        let zero = self.s.m.i32(0);
        let count = self.raw_dwords(h, zero, 1)[0];
        // min(slot, count): past the slots, the zero entry after them.
        let slot = self.s.op(
            c,
            "binary.i32",
            Attr::ReadNone,
            self.s.t.i32,
            40,
            &[slot, count],
        );
        self.s.m.tag(slot, Tag::Clamp);
        let one = self.s.m.i32(1);
        let entry = self.s.m.bin(c, Bin::Add, slot, one);
        let three = self.s.m.i32(3);
        let byte = self.s.m.bin(c, Bin::Shl, entry, three);
        let words = self.raw_dwords(h, byte, 2);
        Ok((words[0], words[1]))
    }
}
