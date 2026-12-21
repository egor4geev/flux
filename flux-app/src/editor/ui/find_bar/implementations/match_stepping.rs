//! Moving between matches: the one around the selection, the next, the previous.

use std::ops::Range;

// --- Choosing a match: matches are in ascending order, non-overlapping ---

/// The first match that ends after `pos` (contains `pos` or lies to the right of it); past the end,
/// the first one (wrapping around).
pub(in crate::editor::ui::find_bar) fn match_around(
    matches: &[Range<usize>],
    pos: usize,
) -> Option<usize> {
    wrap_forward(matches, matches.partition_point(|m| m.end <= pos))
}

/// The first match that starts at `pos` or to the right of it; wraps around.
pub(in crate::editor::ui::find_bar) fn next_match(
    matches: &[Range<usize>],
    pos: usize,
) -> Option<usize> {
    wrap_forward(matches, matches.partition_point(|m| m.start < pos))
}

/// The last match that ends at `pos` or to the left of it; wrapping around, the last one.
fn previous_match(matches: &[Range<usize>], pos: usize) -> Option<usize> {
    if matches.is_empty() {
        return None;
    }
    let after = matches.partition_point(|m| m.end <= pos);
    Some(after.checked_sub(1).unwrap_or(matches.len() - 1))
}

fn wrap_forward(matches: &[Range<usize>], index: usize) -> Option<usize> {
    if matches.is_empty() {
        None
    } else if index == matches.len() {
        Some(0)
    } else {
        Some(index)
    }
}

/// The next (`backward`: previous) match from the selection `from..to`; the selected match itself
/// is skipped.
pub(in crate::editor::ui::find_bar) fn step_index(
    matches: &[Range<usize>],
    from: usize,
    to: usize,
    backward: bool,
) -> Option<usize> {
    if backward {
        previous_match(matches, from)
    } else {
        next_match(matches, to)
    }
}

/// The match that coincides with the selection `from..to`.
pub(in crate::editor::ui::find_bar) fn exact_match(
    matches: &[Range<usize>],
    from: usize,
    to: usize,
) -> Option<usize> {
    let index = matches.partition_point(|m| m.start < from);
    matches
        .get(index)
        .filter(|m| m.start == from && m.end == to)
        .map(|_| index)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// "ab let cd let ef let": the matches of let are 3..6, 10..13, 17..20.
    const MATCHES: [Range<usize>; 3] = [3..6, 10..13, 17..20];

    #[test]
    fn incremental_search_finds_the_match_around_or_after_the_selection() {
        assert_eq!(match_around(&MATCHES, 0), Some(0));
        // A cursor inside a word, or right before it, yields the word itself.
        assert_eq!(match_around(&MATCHES, 4), Some(0));
        assert_eq!(match_around(&MATCHES, 3), Some(0));
        // Right after the word, the next one.
        assert_eq!(match_around(&MATCHES, 6), Some(1));
        // After the last one, wraps around to the first.
        assert_eq!(match_around(&MATCHES, 20), Some(0));
        assert_eq!(match_around(&[], 5), None);
    }

    #[test]
    fn next_and_previous_skip_the_selected_match_and_wrap() {
        // The second match is selected.
        assert_eq!(step_index(&MATCHES, 10, 13, false), Some(2));
        assert_eq!(step_index(&MATCHES, 10, 13, true), Some(0));
        // From the last to the first and vice versa.
        assert_eq!(step_index(&MATCHES, 17, 20, false), Some(0));
        assert_eq!(step_index(&MATCHES, 3, 6, true), Some(2));
        // The cursor is between matches.
        assert_eq!(step_index(&MATCHES, 8, 8, false), Some(1));
        assert_eq!(step_index(&MATCHES, 8, 8, true), Some(0));
        // The cursor at the start of a match: that match is the next one.
        assert_eq!(step_index(&MATCHES, 10, 10, false), Some(1));
        // The cursor inside a match: backward gives the previous match, forward the next.
        assert_eq!(step_index(&MATCHES, 11, 11, true), Some(0));
        assert_eq!(step_index(&MATCHES, 11, 11, false), Some(2));
        assert_eq!(step_index(&[], 0, 0, false), None);
        assert_eq!(step_index(&[], 0, 0, true), None);
    }

    #[test]
    fn exact_match_needs_the_same_range() {
        assert_eq!(exact_match(&MATCHES, 10, 13), Some(1));
        assert_eq!(exact_match(&MATCHES, 10, 12), None);
        assert_eq!(exact_match(&MATCHES, 11, 11), None);
        assert_eq!(exact_match(&MATCHES, 30, 30), None);
    }

    #[test]
    fn after_a_replacement_the_next_match_is_selected() {
        // Replaced the second match: the insertion ends at 12, the next match starts at 17.
        assert_eq!(next_match(&MATCHES, 12), Some(2));
        // Replaced the last one: wraps around to the first.
        assert_eq!(next_match(&MATCHES, 25), Some(0));
    }
}
