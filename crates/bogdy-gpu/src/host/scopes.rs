//! The ExecuteCommandLists calls inside a submission's fence groups
//! (`BOGDY_EXEC_SCOPES`, larp #3330, GPL-3.0): a call is cut where a title
//! texture is named again after a SyncAfter NONE or before a SyncBefore NONE.

use super::FastMap;

#[derive(Default)]
pub(super) struct Scopes {
    on: bool,
    named: FastMap<usize, bool>,
    cuts: Vec<usize>,
}

impl Scopes {
    pub(super) fn new(on: bool) -> Scopes {
        Scopes { on, ..Default::default() }
    }

    /// A fence group ends: the scope ends with it.
    pub(super) fn end(&mut self) {
        self.named.clear();
    }

    /// A title list starting at `first` in the submission's lists names
    /// these host copies with their before/after NONE sides.
    pub(super) fn title(&mut self, first: usize, named: impl IntoIterator<Item = (usize, [bool; 2]), IntoIter: Clone>) {
        if !self.on {
            return;
        }
        let uses = named.into_iter().map(|(copy, [before, after])| (copy, before, after));
        if crate::barriers::scope_cut(&mut self.named, uses) {
            self.cuts.push(first);
        }
    }

    /// The copyback list pushed at the end of `lists`.
    pub(super) fn copyback<T>(&mut self, lists: &mut Vec<T>, list: T, sources: &[(usize, bool, bool)]) {
        if self.on && crate::barriers::scope_cut(&mut self.named, sources.iter().copied()) {
            self.cuts.push(lists.len());
        }
        lists.push(list);
    }

    /// `n` lists were put in front of the submission's.
    pub(super) fn shift(&mut self, n: usize) {
        for cut in &mut self.cuts {
            *cut += n;
        }
    }

    /// `lists` (at `base` in the submission) in calls to `call`, cut at the scopes' ends.
    pub(super) fn execute<T>(&self, lists: &[T], base: usize, mut call: impl FnMut(&[T])) {
        let mut from = 0;
        for &cut in &self.cuts {
            let at = cut.saturating_sub(base).min(lists.len());
            if at > from {
                call(&lists[from..at]);
                from = at;
            }
        }
        if from < lists.len() {
            call(&lists[from..]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn calls(scopes: &Scopes, lists: &[&'static str], base: usize) -> Vec<Vec<&'static str>> {
        let mut out = Vec::new();
        scopes.execute(lists, base, |c| out.push(c.to_vec()));
        out
    }

    #[test]
    fn should_send_everything_in_one_call_when_off() {
        let mut scopes = Scopes::new(false);
        scopes.title(0, [(7, [false; 2])]);
        scopes.title(1, [(7, [true, false])]);
        assert_eq!(calls(&scopes, &["a", "b"], 0), vec![vec!["a", "b"]]);
    }

    #[test]
    fn should_cut_before_sync_before_none_on_a_named_texture() {
        let mut scopes = Scopes::new(true);
        scopes.title(0, [(7, [false; 2])]);
        scopes.title(1, [(7, [true, false])]);
        assert_eq!(calls(&scopes, &["read", "from undefined"], 0), vec![vec!["read"], vec!["from undefined"]]);
    }

    #[test]
    fn should_not_cut_across_a_fence_group_end_and_keep_bases() {
        let mut scopes = Scopes::new(true);
        scopes.title(0, [(7, [false; 2])]);
        scopes.end();
        scopes.title(1, [(8, [false; 2])]);
        scopes.title(2, [(7, [true, false])]);
        // Group one is lists 0..1, group two lists 1..3 (base 1): the fence ended the scope, no cut.
        assert_eq!(calls(&scopes, &["read"], 0), vec![vec!["read"]]);
        assert_eq!(calls(&scopes, &["unrelated", "from undefined"], 1), vec![vec!["unrelated", "from undefined"]]);
        // Inside one group the cut lands at its base-relative place.
        scopes.title(3, [(8, [true, false])]);
        assert_eq!(calls(&scopes, &["x", "y", "z"], 1), vec![vec!["x", "y"], vec!["z"]]);
    }

    #[test]
    fn should_cut_the_copyback_after_a_discard_and_shift_with_a_prefix() {
        let mut lists = vec!["write", "discard"];
        let mut scopes = Scopes::new(true);
        scopes.title(1, [(7, [false, true])]);
        scopes.copyback(&mut lists, "readback", &[(7, true, true)]);
        scopes.shift(1);
        let mut with_prefix = vec!["mips"];
        with_prefix.extend(lists);
        assert_eq!(calls(&scopes, &with_prefix, 0), vec![vec!["mips", "write", "discard"], vec!["readback"]]);
    }
}
