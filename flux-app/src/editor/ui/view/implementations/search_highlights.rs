use flux_core::{Assoc, ChangeSet};

use crate::editor::ui::view::SearchHighlights;

impl SearchHighlights {
    /// Shifts the matches by an edit; those that collapse to empty are removed.
    pub(in crate::editor::ui::view) fn map(&mut self, changes: &ChangeSet) {
        let positions = self
            .matches
            .iter()
            .flat_map(|m| [(m.start, Assoc::After), (m.end, Assoc::Before)]);
        let mapped = changes.map_sorted(positions);
        let active = self.active.take();
        let mut matches = Vec::with_capacity(self.matches.len());
        for (i, &[start, end]) in mapped.as_chunks::<2>().0.iter().enumerate() {
            if start < end {
                if active == Some(i) {
                    self.active = Some(matches.len());
                }
                matches.push(start..end);
            }
        }
        self.matches = matches;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn highlights(matches: &[(usize, usize)], active: Option<usize>) -> SearchHighlights {
        SearchHighlights {
            matches: matches.iter().map(|&(start, end)| start..end).collect(),
            active,
        }
    }

    /// An edit of a document of length `len`: `(from, to, insertion)`.
    fn mapped(
        search: &SearchHighlights,
        len: usize,
        changes: Vec<(usize, usize, Option<&str>)>,
    ) -> SearchHighlights {
        let changes = changes
            .into_iter()
            .map(|(from, to, text)| (from, to, text.map(str::to_string)));
        let mut search = search.clone();
        search.map(&ChangeSet::from_changes(len, changes));
        search
    }

    #[test]
    fn matches_shift_with_edits_before_them() {
        // "ab foo cd foo": the matches of foo are 3..6 and 10..13.
        let search = highlights(&[(3, 6), (10, 13)], Some(1));
        let got = mapped(&search, 13, vec![(0, 0, Some("xx"))]);
        assert_eq!(got, highlights(&[(5, 8), (12, 15)], Some(1)));
    }

    #[test]
    fn text_typed_at_match_edges_is_not_highlighted() {
        let search = highlights(&[(3, 6)], Some(0));
        let got = mapped(&search, 13, vec![(3, 3, Some("<")), (6, 6, Some(">"))]);
        assert_eq!(got, highlights(&[(4, 7)], Some(0)));
    }

    #[test]
    fn deleted_matches_disappear_and_active_follows_its_match() {
        let search = highlights(&[(3, 6), (10, 13)], Some(1));
        // The first match was deleted entirely: the current one is now the first in order.
        let got = mapped(&search, 13, vec![(2, 7, None)]);
        assert_eq!(got, highlights(&[(5, 8)], Some(0)));
        // The current match was deleted: there is no current match.
        let got = mapped(&search, 13, vec![(9, 13, None)]);
        assert_eq!(got, highlights(&[(3, 6)], None));
    }

    #[test]
    fn edits_inside_a_match_resize_it() {
        let search = highlights(&[(3, 6)], None);
        let got = mapped(&search, 13, vec![(4, 5, Some("ooo"))]);
        assert_eq!(got, highlights(&[(3, 8)], None));
    }
}
