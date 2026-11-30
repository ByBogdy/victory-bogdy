//! Cross-half UAV write-then-read order in console wave64 compute programs
//! (From trustno1-coder/VIctory-NVIDIA #2421, 46e7ee98; fixes Marvisak/VIctory#3766).
//!
//! A console wave64 compute program of more than 32 threads may have lanes
//! of one half of a wave store to a UAV and lanes of the other half load the
//! same place later, without an `s_barrier`: the console's wave runs them in
//! program order. A host that compiles the program in waves of 32 splits the
//! console wave in two host waves that need not run in that order (upstream's
//! negative control: 8,192 of 8,192 stale reads on an RTX 5080). Upstream
//! asks a 64-lane host for `WaveSize(64)` and puts barriers in on 32-lane
//! hosts; on our RDNA hosts (64 lanes) only the first part applies: the
//! translation asks for the console's wave size, so the driver cannot pick
//! wave32 for it. Only [`needed`], the question whether such an order
//! exists, is ported (`VICTORY_UAV_ORDER=0`: not asked, as before).

use std::collections::{HashMap, HashSet};

use crate::gfx10::Fields;
use crate::ir::Program;
use crate::native::{NativeProgram, ResourceType, RootType, UsedResource};
use crate::resource::{Address, CODE, MEMORY, Resources, Role, Site, Source};
use crate::structure::{LaneExit, Structured};

/// What a UAV access does, for the order.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Op {
    Read,
    Write,
    Atomic,
    Sync,
}

/// The used-resource entry a descriptor source names (`Lower::used_kind`).
fn used_kind_of<'a>(
    native: &'a NativeProgram,
    scalar: &HashMap<Site, Address>,
    src: &Source,
) -> Option<&'a UsedResource> {
    if let Source::Phi { args, .. } | Source::Select { args, .. } | Source::Lanes { args, .. } = src
    {
        return used_kind_of(native, scalar, args.first()?);
    }
    if let Source::LanePhi { args, .. } = src {
        return args
            .iter()
            .flatten()
            .find_map(|a| used_kind_of(native, scalar, a));
    }
    if let Source::Built { address, .. } = src {
        let rp = native.layout.get(address.param)?;
        return native
            .used
            .iter()
            .find(|u| u.root == RootType::Descriptor && u.user_data == rp.user_data);
    }
    let (Source::Loaded { load, first } | Source::Fetched { load, first }) = src else {
        return None;
    };
    let a = scalar.get(load)?;
    let rp = native.layout.get(a.param)?;
    if rp.root != RootType::Table {
        return None;
    }
    let dword = (a.offset / 4) + u32::from(*first);
    native
        .used
        .iter()
        .filter(|u| {
            u.root == RootType::Table
                && u.user_data == rp.user_data
                && u.table_offset_dwords <= dword
        })
        .max_by_key(|u| u.table_offset_dwords)
}

/// Whether a UAV load (or a UAV atomic after a plain UAV store) of `p` can
/// follow a UAV store or atomic with no `s_barrier` between them (one in a
/// block of `fence_only` does not count): upstream's `UavOrder::needed` with
/// no block every thread of the group reaches (a 64-lane host puts no
/// barriers in).
pub(super) fn needed(
    p: &Program,
    st: &Structured,
    native: &NativeProgram,
    res: &Resources,
    fence_only: &HashSet<usize>,
) -> bool {
    let n = st.exits.len().min(p.blocks.len());
    if n == 0 {
        return false;
    }
    let scalar: HashMap<Site, Address> = res.scalar.iter().copied().collect();
    let descriptors: HashMap<(Site, bool), &Source> = res
        .descriptors
        .iter()
        .map(|d| ((d.site, d.role == Role::Sampler), &d.source))
        .collect();
    let is_uav_descriptor = |site: Site| -> bool {
        descriptors
            .get(&(site, false))
            .copied()
            .and_then(|src| used_kind_of(native, &scalar, src))
            .is_some_and(|u| u.kind == ResourceType::Uav)
    };

    let mut ops: Vec<Vec<Op>> = vec![Vec::new(); n];
    let (mut has_write, mut has_atomic, mut has_read) = (false, false, false);
    for (b, blk) in p.blocks.iter().enumerate().take(n) {
        for (i, inst) in blk.insts.iter().enumerate() {
            let name = inst.name();
            let op = match &inst.fields {
                Fields::Sopp { .. } if name == "s_barrier" && !fence_only.contains(&b) => {
                    Some(Op::Sync)
                }
                Fields::Buffer { lds: false, .. } => {
                    if name.contains("store") {
                        Some(Op::Write)
                    } else if name.contains("atomic") {
                        Some(Op::Atomic)
                    } else if (name.starts_with("buffer_load_")
                        || name.starts_with("tbuffer_load_"))
                        && is_uav_descriptor((b, i))
                    {
                        Some(Op::Read)
                    } else {
                        None
                    }
                }
                Fields::Image { .. } => {
                    if name.starts_with("image_store") {
                        Some(Op::Write)
                    } else if name.starts_with("image_atomic_") {
                        Some(Op::Atomic)
                    } else if name.starts_with("image_load") && is_uav_descriptor((b, i)) {
                        Some(Op::Read)
                    } else {
                        None
                    }
                }
                Fields::Flat { lds: false, .. } if name.starts_with("global_") => {
                    if name.starts_with("global_load_") {
                        let mutable = scalar.get(&(b, i)).is_some_and(|a| {
                            if a.param == CODE {
                                false
                            } else if a.param == MEMORY {
                                true
                            } else {
                                native.layout.get(a.param).is_some_and(|rp| {
                                    native.used.iter().any(|u| {
                                        u.root == RootType::Descriptor
                                            && u.user_data == rp.user_data
                                            && u.kind == ResourceType::Uav
                                    })
                                })
                            }
                        });
                        mutable.then_some(Op::Read)
                    } else if name.starts_with("global_atomic_") {
                        Some(Op::Atomic)
                    } else {
                        Some(Op::Write)
                    }
                }
                Fields::Smem { .. }
                    if name.starts_with("s_load_dword")
                        && scalar.get(&(b, i)).is_some_and(|a| a.param == MEMORY) =>
                {
                    Some(Op::Read)
                }
                _ => None,
            };
            if let Some(op) = op {
                match op {
                    Op::Write => has_write = true,
                    Op::Atomic => has_atomic = true,
                    Op::Read => has_read = true,
                    Op::Sync => {}
                }
                ops[b].push(op);
            }
        }
    }
    if (!has_write && !has_atomic) || (!has_read && !(has_write && has_atomic)) {
        return false;
    }

    let mut succ: Vec<Vec<usize>> = vec![Vec::new(); n];
    for (b, e) in st.exits.iter().enumerate().take(n) {
        match *e {
            LaneExit::Jump(t) if t < n => succ[b].push(t),
            LaneExit::Branch {
                taken, not_taken, ..
            } => {
                if taken < n {
                    succ[b].push(taken);
                }
                if not_taken < n {
                    succ[b].push(not_taken);
                }
            }
            // An indirect exit: any read, or an atomic beside a store, may
            // follow (upstream fences all of them).
            LaneExit::Indirect => {
                return ops
                    .iter()
                    .flatten()
                    .any(|&op| op == Op::Read || op == Op::Atomic && has_write);
            }
            _ => {}
        }
    }

    // Forward: whether a store (`ds`) or an atomic (`da`) may be in flight
    // since the last barrier on entry to each block.
    let rpo: Vec<usize> = crate::ir::reverse_postorder(&p.blocks)
        .into_iter()
        .filter(|&b| b < n)
        .collect();
    let mut in_state = vec![(false, false); n];
    let mut changed = true;
    while changed {
        changed = false;
        for &b in &rpo {
            let (mut ds, mut da) = in_state[b];
            for &op in &ops[b] {
                match op {
                    Op::Sync => (ds, da) = (false, false),
                    Op::Read => {}
                    Op::Atomic => da = true,
                    Op::Write => ds = true,
                }
            }
            if ds || da {
                for &t in &succ[b] {
                    let prev = in_state[t];
                    let next = (prev.0 || ds, prev.1 || da);
                    if next != prev {
                        in_state[t] = next;
                        changed = true;
                    }
                }
            }
        }
    }
    rpo.iter().any(|&b| {
        let (mut ds, mut da) = in_state[b];
        for &op in &ops[b] {
            match op {
                Op::Sync => (ds, da) = (false, false),
                Op::Read if ds || da => return true,
                Op::Read => {}
                Op::Atomic if ds => return true,
                Op::Atomic => da = true,
                Op::Write => ds = true,
            }
        }
        false
    })
}
