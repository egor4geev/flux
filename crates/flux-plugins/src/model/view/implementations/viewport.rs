use std::collections::{HashMap, HashSet};

use flux_plugin::api::ui::{TreeRow, View};
use gpui::{Bounds, Pixels, px};

use crate::model::view::TreeState;

pub(crate) const DEFAULT_PAGE_ROWS: usize = 20;

/// How tall a row as tall as its texts is, about: two lines.
const WRAPPED_ROW: f32 = 48.;

/// Counts the rows to advance on the UI thread, leaving one row of overlap.
pub(crate) fn page_rows(height: f32, tree: &TreeState) -> usize {
    if height <= 0. {
        return DEFAULT_PAGE_ROWS;
    }
    let row = match tree.wrapped {
        true => WRAPPED_ROW,
        false => tree.row_height(),
    };
    ((height / row) as usize).saturating_sub(1).max(1)
}

/// Chooses the next field on the UI thread for a nonempty focus order.
pub(crate) fn next_field(current: Option<usize>, forward: bool, len: usize) -> usize {
    match (current, forward) {
        (Some(index), true) => (index + 1) % len,
        (Some(index), false) => (index + len - 1) % len,
        (None, true) => 0,
        (None, false) => len - 1,
    }
}

/// An element whose bottom edge is in the content's visible area, across from it: a popup can
/// open under it. One scrolled above or below is out of sight.
pub(crate) fn in_sight(element: Bounds<Pixels>, area: Bounds<Pixels>) -> bool {
    element.bottom() > area.top()
        && element.bottom() <= area.bottom() + px(1.)
        && element.right() > area.left()
        && element.left() < area.right()
}

/// Line breaks and tabs as spaces: the byte length stays the same.
pub(crate) fn single_line(text: &str) -> String {
    text.replace(['\n', '\r', '\t'], " ")
}

/// The plugin shows another screen (its list → a task's details, the loading → the board): the
/// root is another element, or most of the elements are new — a plugin may name the roots of all
/// its screens alike.
pub(crate) fn another_screen(before: &View, after: &View) -> bool {
    let (Some(old_root), Some(new_root)) = (before.elements.first(), after.elements.first()) else {
        return false;
    };
    if old_root.id != new_root.id {
        return true;
    }
    let old: HashSet<&str> = before
        .elements
        .iter()
        .map(|element| element.id.as_str())
        .collect();
    let kept = after
        .elements
        .iter()
        .filter(|element| old.contains(element.id.as_str()))
        .count();
    kept * 2 < after.elements.len()
}

/// The rows of `new` that `old` didn't have (by key), in their order, each with the side it comes
/// from ([`Arrival::side`](crate::model::view::Arrival::side)). In a tree of cards — `moves`: each card's column before, and this
/// tree's column — a card from another column comes from that column's side; any other row
/// unfolds in place.
pub(in crate::model::view) fn came_in(
    old: &[TreeRow],
    new: &[TreeRow],
    moves: Option<(&HashMap<String, usize>, usize)>,
) -> Vec<(String, f32)> {
    let old: HashSet<&str> = old.iter().map(|row| row.key.as_str()).collect();
    new.iter()
        .filter(|row| !old.contains(row.key.as_str()))
        .map(|row| {
            let from = moves.and_then(|(columns, column)| Some((*columns.get(&row.key)?, column)));
            let side = match from {
                Some((from, to)) if from < to => -1.,
                Some((from, to)) if from > to => 1.,
                _ => 0.,
            };
            (row.key.clone(), side)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_anchor_scrolled_out_of_sight_isnt_one() {
        let area = Bounds::new(
            gpui::point(px(0.), px(100.)),
            gpui::size(px(300.), px(400.)),
        );
        let at = |y: f32| Bounds::new(gpui::point(px(20.), px(y)), gpui::size(px(80.), px(20.)));
        assert!(in_sight(at(120.), area));
        // Its bottom edge at the area's bottom: still in sight.
        assert!(in_sight(at(480.), area));
        // Scrolled below the area, or above it.
        assert!(!in_sight(at(490.), area));
        assert!(!in_sight(at(60.), area));
        assert!(!in_sight(at(900.), area));
    }

    #[test]
    fn single_line_keeps_byte_lengths() {
        let text = "a\tb\nc\r";
        assert_eq!(single_line(text), "a b c ");
        assert_eq!(single_line(text).len(), text.len());
    }

    #[test]
    fn field_focus_wraps_in_both_directions() {
        assert_eq!(next_field(None, true, 3), 0);
        assert_eq!(next_field(None, false, 3), 2);
        assert_eq!(next_field(Some(0), false, 3), 2);
        assert_eq!(next_field(Some(2), true, 3), 0);
    }

    #[test]
    fn paging_overlaps_one_row_and_always_advances() {
        let tree = TreeState::new();
        assert_eq!(page_rows(0., &tree), DEFAULT_PAGE_ROWS);
        assert_eq!(page_rows(12., &tree), 1);
        assert_eq!(page_rows(110., &tree), 3);
    }
}
