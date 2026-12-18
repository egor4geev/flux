use crate::model::selection::{Range, Selection};
use crate::transaction::ChangeSet;

impl Selection {
    pub fn new(ranges: Vec<Range>, primary: usize) -> Self {
        assert!(
            !ranges.is_empty(),
            "selection must contain at least one range"
        );
        let primary = primary.min(ranges.len() - 1);
        Self { ranges, primary }.normalize()
    }

    pub fn single(anchor: usize, head: usize) -> Self {
        Self::from_range(Range::new(anchor, head))
    }

    pub fn point(pos: usize) -> Self {
        Self::from_range(Range::point(pos))
    }

    pub fn from_range(range: Range) -> Self {
        Self {
            ranges: vec![range],
            primary: 0,
        }
    }

    pub fn primary(&self) -> Range {
        self.ranges[self.primary]
    }

    pub fn primary_index(&self) -> usize {
        self.primary
    }

    pub fn ranges(&self) -> &[Range] {
        &self.ranges
    }

    /// The number of selections (cursors).
    #[allow(
        clippy::len_without_is_empty,
        reason = "a selection is never empty: is_empty would always be false"
    )]
    pub fn len(&self) -> usize {
        self.ranges.len()
    }

    pub fn iter(&self) -> impl Iterator<Item = &Range> {
        self.ranges.iter()
    }

    /// Applies `f` to every selection and normalizes the result again.
    pub fn transform(&self, f: impl FnMut(&Range) -> Range) -> Self {
        Self {
            ranges: self.ranges.iter().map(f).collect(),
            primary: self.primary,
        }
        .normalize()
    }

    pub fn map(&self, changes: &ChangeSet) -> Self {
        self.transform(|range| range.map(changes))
    }

    fn normalize(mut self) -> Self {
        let primary_range = self.ranges[self.primary];
        self.ranges.sort_by_key(|range| range.from());

        let mut merged: Vec<Range> = Vec::with_capacity(self.ranges.len());
        let mut primary = 0;
        for range in self.ranges {
            match merged.last_mut() {
                Some(last) if last.overlaps(&range) => *last = last.merge(&range),
                _ => merged.push(range),
            }
            if range == primary_range {
                primary = merged.len() - 1;
            }
        }
        Self {
            ranges: merged,
            primary,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_sorts_and_merges() {
        let sel = Selection::new(
            vec![
                Range::new(10, 12),
                Range::point(3),
                Range::new(11, 15),
                Range::point(3),
            ],
            2,
        );
        assert_eq!(sel.ranges(), &[Range::point(3), Range::new(10, 15)]);
        assert_eq!(sel.primary(), Range::new(10, 15));
    }

    #[test]
    fn adjacent_ranges_stay_separate() {
        let sel = Selection::new(vec![Range::new(0, 2), Range::new(2, 4)], 0);
        assert_eq!(sel.len(), 2);
    }

    #[test]
    fn merge_keeps_direction() {
        let sel = Selection::new(vec![Range::new(5, 2), Range::new(4, 1)], 0);
        assert_eq!(sel.ranges(), &[Range::new(5, 1)]);
    }
}
