//! The texts drawn in a frame and the selection painted over them.

use std::cell::RefCell;
use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;

use flux_agent::EntryId;
use gpui::{Hsla, TextRun};

use crate::base::ui::selection::{Point, Selection, Texts};

/// The selected bytes of the text `index` (of `len` bytes) under the selection `start..end`.
pub fn range_in(start: Point, end: Point, index: usize, len: usize) -> Option<Range<usize>> {
    if index < start.text || index > end.text {
        return None;
    }
    let from = if index == start.text { start.byte } else { 0 };
    let to = if index == end.text { end.byte } else { len };
    let range = from.min(len)..to.min(len);
    (!range.is_empty()).then_some(range)
}

/// The drawn texts of the messages in view, by entry.
pub type Drawn = Rc<RefCell<HashMap<EntryId, Texts>>>;

/// Forgets the texts of messages not drawn in the frame before `frame` (scrolled away), but those
/// of the selection's message.
pub fn prune(drawn: &Drawn, frame: u64, selection: Option<&Selection>) {
    drawn.borrow_mut().retain(|entry, texts| {
        texts.frame + 1 >= frame || selection.is_some_and(|selection| selection.entry == *entry)
    });
}

/// `runs` with `range` on `color`'s background.
pub(in crate::base::ui::selection) fn paint(
    runs: Vec<TextRun>,
    range: Range<usize>,
    color: Hsla,
) -> Vec<TextRun> {
    let mut out = Vec::with_capacity(runs.len() + 2);
    let mut start = 0;
    for run in runs {
        let end = start + run.len;
        let mut at = start;
        for (from, to, inside) in [
            (start, range.start.clamp(start, end), false),
            (
                range.start.clamp(start, end),
                range.end.clamp(start, end),
                true,
            ),
            (range.end.clamp(start, end), end, false),
        ] {
            if to > from {
                let mut piece = run.clone();
                piece.len = to - from;
                if inside {
                    piece.background_color = Some(color);
                }
                out.push(piece);
                at = to;
            }
        }
        debug_assert_eq!(at, end);
        start = end;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runs_split_around_the_selection() {
        let run = |len| TextRun {
            len,
            font: gpui::font(crate::base::theme::UI_FONT),
            color: gpui::black(),
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let color = gpui::red();
        let painted = paint(vec![run(4), run(6)], 2..7, color);
        let shape: Vec<_> = painted
            .iter()
            .map(|run| (run.len, run.background_color.is_some()))
            .collect();
        assert_eq!(
            shape,
            [(2, false), (2, true), (3, true), (3, false)].to_vec()
        );
    }
}
