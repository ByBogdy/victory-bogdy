// SPDX-License-Identifier: GPL-3.0-or-later
//! Scalars at per-lane joins (Marvisak/VIctory issue #3562, adapted from PR #3593 by
//! ColorMeBoom, head 1dbf4f46c5b2569caf3bf5122302c3f1c695dd0b). On the console a scalar
//! register is one value per wave: where some lanes of a wave take a branch and the rest
//! skip it, the wave runs the branch and every lane reads what it left after the join. The
//! per-lane form keeps each lane's own path's value, so the lanes that skipped the branch
//! still read the old one. [`Lower::wave_scalars`] gives every lane the wave's value
//! instead, where one host wave holds one console wave.

use super::*;

impl Lower<'_> {
    /// Each predecessor of IR block `b` (by its index in `preds`): its rank in code order,
    /// 0 the first.
    pub(super) fn pred_ranks(&self, b: usize) -> Vec<u32> {
        let p = self.x.p;
        let preds = &p.blocks[b].preds;
        preds
            .iter()
            .map(|&q| {
                let at = p.blocks[q].offset;
                preds.iter().filter(|&&r| p.blocks[r].offset < at).count() as u32
            })
            .collect()
    }

    /// Whether every lane enters IR block `b` along the edge the console's wave takes:
    /// every branch into it is uniform (SCC values). A per-lane branch into the join (an
    /// EXEC skip, a loop's per-lane exit) is where lanes would take edges the wave did not.
    fn uniform_join(&self, b: usize) -> bool {
        let st = self.x.st;
        let preds = &self.x.p.blocks[b].preds;
        preds
            .iter()
            .filter(|&&q| self.block[q].is_some())
            .all(|&q| match st.exits[q] {
                LaneExit::Branch {
                    when,
                    taken,
                    not_taken,
                } if taken != not_taken => st
                    .bools
                    .support(when)
                    .iter()
                    .all(|a| matches!(a, Atom::Uniform(_))),
                _ => true,
            })
    }

    /// At the start of IR block `b`, after its phis: a scalar the console wave holds is one
    /// value. Where its lanes reach `b` along different edges (a per-lane join), each scalar
    /// phi takes, in every lane, the value of a lane that came from the latest predecessor
    /// (in code order) any lane came from: the path the console's wave ran last. Only with
    /// the console's lanes (one host wave is the console's), not at loop headers, not past a
    /// loop between the branch and the join, and never for masks or EXEC.
    pub(super) fn wave_scalars(&mut self, b: usize) {
        let p = self.x.p;
        if !self.console_lanes || self.s.mesh.is_some() || self.uniform_join(b) {
            return;
        }
        let preds: Vec<usize> = p.blocks[b]
            .preds
            .iter()
            .copied()
            .filter(|&q| self.block[q].is_some())
            .collect();
        if preds.len() < 2 || preds.iter().any(|&q| self.rpo[b] <= self.rpo[q]) {
            return;
        }
        // A loop between the branch and the join: lanes leave it on their own rounds, and
        // the per-lane form's scalars there are each lane's own (a round count), not the
        // wave's, so no one lane's is the console's.
        let from = preds.iter().map(|&q| self.rpo[q]).min().unwrap_or(0);
        if self
            .counters
            .keys()
            .any(|&h| from < self.rpo[h] && self.rpo[h] < self.rpo[b])
        {
            return;
        }
        let scalars: Vec<(Value, V)> = p.blocks[b]
            .phis
            .iter()
            .filter(|phi| matches!(phi.reg, Reg::S(c) if c != EXEC && c != EXEC + 1))
            .filter(|phi| {
                !self.x.st.masks.contains_key(&phi.value)
                    && !self.x.st.highs.contains_key(&phi.value)
            })
            .filter_map(|phi| match self.vals.get(&phi.value) {
                Some(&Val::I32(x)) => Some((phi.value, x)),
                _ => None,
            })
            .collect();
        if scalars.is_empty() {
            return;
        }
        let c = self.cur;
        let i32t = self.s.t.i32;
        let rank = self.s.m.phi(c, i32t);
        self.edge_ranks.push((rank, b));
        // DXIL WaveActiveOp kinds: 3 maximum, 2 minimum; 1 unsigned.
        let (max, min, unsigned) = (self.s.m.i8(3), self.s.m.i8(2), self.s.m.i8(1));
        let last = self.s.op(
            c,
            "waveActiveOp.i32",
            Attr::NoUnwind,
            i32t,
            119,
            &[rank, max, unsigned],
        );
        let mine = self.s.m.cmp(c, pred::EQ, rank, last);
        let lane = self.lane_index();
        let none = self.s.m.i32(u32::MAX);
        let candidate = self.s.m.select(c, mine, lane, none);
        let from = self.s.op(
            c,
            "waveActiveOp.i32",
            Attr::NoUnwind,
            i32t,
            119,
            &[candidate, min, unsigned],
        );
        self.s.flags |= flags::WAVE_OPS;
        for (value, x) in scalars {
            let wave = self.read_lane(x, from);
            self.vals.insert(value, Val::I32(wave));
        }
    }
}
