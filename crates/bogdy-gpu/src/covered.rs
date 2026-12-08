//! `BOGDY_REFRESH_COVERED=1` (default off): a refresh of a range that an
//! earlier one of the same list already covers, with no title copy between,
//! is not recorded again (the rule the exact-range set already goes by).

/// The ranges refreshed per host copy: disjoint `[start, end)`, in order,
/// ranges that overlap or touch joined.
#[derive(Default)]
pub(crate) struct Covered(std::collections::HashMap<usize, Vec<(usize, usize)>>);

impl Covered {
    /// Notes `[start, end)` of `copy`; false if it was covered already.
    pub(crate) fn add(&mut self, copy: usize, start: usize, end: usize) -> bool {
        let ranges = self.0.entry(copy).or_default();
        // The first range that overlaps or touches the new one.
        let from = ranges.partition_point(|r| r.1 < start);
        if ranges.get(from).is_some_and(|r| r.0 <= start && end <= r.1) {
            return false;
        }
        let to = from + ranges[from..].partition_point(|r| r.0 <= end);
        let joined = ranges[from..to].iter().fold((start, end), |j, r| (j.0.min(r.0), j.1.max(r.1)));
        ranges.splice(from..to, [joined]);
        true
    }

    pub(crate) fn clear(&mut self) {
        self.0.clear();
    }
}

pub(crate) fn on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("BOGDY_REFRESH_COVERED").is_ok_and(|v| v.trim() == "1"))
}

#[cfg(test)]
mod tests {
    use super::Covered;

    #[test]
    fn should_skip_only_ranges_wholly_covered() {
        let mut c = Covered::default();
        assert!(c.add(1, 100, 200));
        assert!(!c.add(1, 100, 200));
        assert!(!c.add(1, 120, 180));
        assert!(c.add(1, 150, 250));
        assert!(!c.add(1, 100, 250));
        assert!(c.add(2, 120, 180));
        c.clear();
        assert!(c.add(1, 120, 180));
    }

    #[test]
    fn should_join_touching_and_bridged_ranges_but_not_gaps() {
        let mut c = Covered::default();
        assert!(c.add(1, 0, 10));
        assert!(c.add(1, 20, 30));
        assert!(c.add(1, 5, 25));
        assert!(!c.add(1, 0, 30));
        assert!(c.add(1, 40, 50));
        assert!(c.add(1, 30, 40));
        assert!(!c.add(1, 0, 50));
        assert!(c.add(1, 51, 60));
        assert!(c.add(1, 50, 52));
    }
}
