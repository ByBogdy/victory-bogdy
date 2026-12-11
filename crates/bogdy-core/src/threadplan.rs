//! The thread plan (V2.1 core T1, `NUCLEO-DESIGN.md` 2.2): how many threads
//! each role gets on this processor, computed once from its topology. Only
//! computed and logged (`bogdy_gpu`'s cores, at the switch line); nothing
//! reads it to place or size threads yet (T3, `BOGDY_CORE_THREADS=1`).
//!
//! Rules: (1) the frame roles (the title's recorders, our submit threads,
//! translators) never exceed the logical processors less two; (2) the
//! title's main thread gets a core of its own (no thread of ours on its
//! SMT sibling) where there are six cores or more with SMT; (3) the main
//! thread and the submit threads on one L3 complex (the last: processor 0
//! takes most interrupts), the bulk work preferring the others; (4) without
//! SMT, our own non-frame roles shrink by 30 % (fork report #139: 8/8 worse).

use std::fmt;

/// What the plan reads of the processor (fastest class, group 0).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Topology {
    /// Logical processors.
    pub logical: usize,
    /// Each L3 complex's physical core indices.
    pub complexes: Vec<Vec<usize>>,
}

impl Topology {
    /// Physical cores, all complexes.
    pub fn physical(&self) -> usize {
        self.complexes.iter().map(Vec::len).sum()
    }

    /// More logical processors than cores.
    pub fn smt(&self) -> bool {
        self.logical > self.physical()
    }

    /// `cores` cores of `threads` logical processors each, `per_l3` cores
    /// to a complex (for tests and for a processor whose caches are unknown).
    pub fn uniform(cores: usize, threads: usize, per_l3: usize) -> Self {
        let per_l3 = per_l3.max(1);
        let complexes = (0..cores).collect::<Vec<_>>().chunks(per_l3).map(<[usize]>::to_vec).collect();
        Topology { logical: cores * threads.max(1), complexes }
    }
}

/// Threads by role.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan {
    pub physical: usize,
    pub logical: usize,
    pub smt: bool,
    pub complexes: usize,
    /// The main thread's core of its own (a physical core index), if any.
    pub main_core: Option<usize>,
    /// The complex of the main and submit threads (index into the topology's).
    pub hot_complex: usize,
    /// The title's recording threads (`BOGDY_SUBRENDER_WORKERS`).
    pub recorders: usize,
    /// Our list translators, once deferred recording exists (pieza 3).
    pub translators: usize,
    /// Relay and land.
    pub submit: usize,
    /// Pipeline workers in the world: background, and for visible draws.
    pub pipelines_background: usize,
    pub pipelines_visible: usize,
    /// Audio: APU workers, XMA decoder.
    pub audio_apu: usize,
    pub audio_xma: usize,
    /// DirectStorage workers.
    pub dstorage: usize,
    /// Texture work: the texture thread, the ahead workers, wide refresh.
    pub textures_ahead: usize,
    pub wide: usize,
}

/// Size class of the processor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tier {
    /// Fewer than six cores.
    Small,
    /// Six or seven.
    Six,
    /// Eight to eleven.
    Eight,
    /// Twelve or more.
    Twelve,
}

fn tier(physical: usize) -> Tier {
    match physical {
        0..=5 => Tier::Small,
        6..=7 => Tier::Six,
        8..=11 => Tier::Eight,
        _ => Tier::Twelve,
    }
}

/// 70 % of `n`, at least one where `n` had any.
fn cut(n: usize) -> usize {
    if n == 0 { 0 } else { (n * 7 / 10).max(1) }
}

/// The plan for `topology`.
pub fn plan(topology: &Topology) -> Plan {
    let physical = topology.physical();
    let logical = topology.logical.max(physical).max(1);
    let smt = topology.smt();
    let tier = tier(physical);
    // (recorders, translators, pipelines bg, visible, apu, dstorage, ahead, wide)
    let (mut recorders, mut translators, mut bg, mut visible, apu, mut dstorage, mut ahead, mut wide) = match tier {
        Tier::Small => (5, 0, 1, 1, 1, 2, 1, 1),
        Tier::Six => (6, 4, 2, 2, 2, 4, 2, 2),
        Tier::Eight => (7, 6, 2, 3, 2, 4, 3, 2),
        Tier::Twelve => (8, 6, 3, 3, 3, 6, 4, 2),
    };
    if !smt {
        recorders = recorders.min(5);
        translators = if tier == Tier::Small { 0 } else { cut(translators) };
        bg = cut(bg);
        visible = cut(visible);
        dstorage = cut(dstorage);
        ahead = cut(ahead);
        wide = cut(wide);
    }
    let submit = 2;
    // Rule 1: the frame roles fit in the logical processors less two. The
    // recorders are the title's (the design table sets them) and, with
    // recording deferred, wait about half the time on the translators, so
    // half of them count; our translators give way first.
    recorders = recorders.min(logical.saturating_sub(1)).max(1);
    let room = logical.saturating_sub(2);
    translators = translators.min(room.saturating_sub(submit + recorders / 2));
    // Rule 3: the last complex with two cores or more is the hot one.
    let hot_complex = topology
        .complexes
        .iter()
        .rposition(|c| c.len() >= 2)
        .unwrap_or_else(|| topology.complexes.len().saturating_sub(1));
    // Rule 2: the hot complex's last core, with six cores or more and SMT.
    let main_core = (smt && physical >= 6)
        .then(|| topology.complexes.get(hot_complex).and_then(|c| c.iter().max().copied()))
        .flatten();
    Plan {
        physical,
        logical,
        smt,
        complexes: topology.complexes.len(),
        main_core,
        hot_complex,
        recorders,
        translators,
        submit,
        pipelines_background: bg,
        pipelines_visible: visible,
        audio_apu: apu,
        audio_xma: 1,
        dstorage,
        textures_ahead: ahead,
        wide,
    }
}

impl fmt::Display for Plan {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}c/{}t, {} L3, main core {} (L3 {}), recorders {}, translators {} (deferred only), submit {}, \
             pipelines {}+{}, audio apu {} xma {}, dstorage {}, textures ahead {}, wide {}",
            self.physical,
            self.logical,
            self.complexes,
            self.main_core.map_or_else(|| "shared".to_owned(), |c| c.to_string()),
            self.hot_complex,
            self.recorders,
            self.translators,
            self.submit,
            self.pipelines_background,
            self.pipelines_visible,
            self.audio_apu,
            self.audio_xma,
            self.dstorage,
            self.textures_ahead,
            self.wide
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_match_the_design_table_when_six_cores_smt() {
        // Ryzen 5 3600X: two CCX of three cores.
        let p = plan(&Topology::uniform(6, 2, 3));
        assert_eq!((p.recorders, p.translators, p.submit), (6, 4, 2));
        assert_eq!((p.pipelines_background, p.pipelines_visible, p.dstorage), (2, 2, 4));
        assert_eq!((p.textures_ahead, p.wide, p.audio_apu), (2, 2, 2));
        assert_eq!((p.main_core, p.hot_complex), (Some(5), 1));
    }

    #[test]
    fn should_match_the_design_table_when_eight_cores_smt() {
        let p = plan(&Topology::uniform(8, 2, 8));
        assert_eq!((p.recorders, p.translators, p.dstorage), (7, 6, 4));
        assert_eq!((p.pipelines_background, p.pipelines_visible, p.textures_ahead), (2, 3, 3));
        assert_eq!((p.main_core, p.hot_complex), (Some(7), 0));
    }

    #[test]
    fn should_match_the_design_table_when_twelve_and_sixteen_cores() {
        let p = plan(&Topology::uniform(12, 2, 6));
        assert_eq!((p.recorders, p.translators, p.dstorage, p.audio_apu), (8, 6, 6, 3));
        assert_eq!(p.main_core, Some(11));
        let p = plan(&Topology::uniform(16, 2, 8));
        assert_eq!((p.recorders, p.pipelines_background, p.pipelines_visible), (8, 3, 3));
        assert_eq!((p.main_core, p.hot_complex), (Some(15), 1));
    }

    #[test]
    fn should_share_the_main_core_and_cut_ours_when_no_smt() {
        let p = plan(&Topology::uniform(6, 1, 6));
        assert_eq!(p.main_core, None);
        assert_eq!((p.recorders, p.dstorage, p.pipelines_background, p.pipelines_visible), (5, 2, 1, 1));
        // Rule 1: no room for translators beside 5 recorders and 2 submit.
        assert_eq!(p.translators, 0);
    }

    #[test]
    fn should_keep_translators_out_when_small() {
        let p = plan(&Topology::uniform(4, 2, 4));
        assert_eq!((p.recorders, p.translators, p.dstorage, p.main_core), (5, 0, 2, None));
        let p = plan(&Topology::uniform(2, 2, 2));
        assert_eq!((p.recorders, p.translators), (3, 0));
    }

    #[test]
    fn should_give_translators_way_when_room_is_short() {
        // 8c/8t: 6 - 2 submit - 5/2 recorders leave 2 of the 4 (6 cut by 30 %).
        let p = plan(&Topology::uniform(8, 1, 8));
        assert_eq!((p.recorders, p.translators), (5, 2));
    }

    #[test]
    fn should_print_one_line() {
        let line = plan(&Topology::uniform(6, 2, 3)).to_string();
        assert!(line.starts_with("6c/12t, 2 L3, main core 5 (L3 1), recorders 6"));
        assert!(!line.contains('\n'));
    }
}
