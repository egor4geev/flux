//! The drawn text store and the ranges selected in it.

use std::cell::RefCell;
use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;

use flux_agent::EntryId;
use gpui::Pixels;

use crate::model::markdown::{Needle, occurrences};
use crate::model::selection::{Point, Selection, Texts};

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

/// Where the match number `active` of `needle` stands in the message `entry` (counted over its
/// texts as they are drawn): the top of its line in the window and the line's height. `None` while
/// the text isn't laid out.
pub fn match_line(
    drawn: &Drawn,
    entry: EntryId,
    needle: &Needle,
    active: usize,
) -> Option<(Pixels, Pixels)> {
    let drawn = drawn.borrow();
    let mut before = 0;
    for text in &drawn.get(&entry)?.texts {
        let found = occurrences(&text.text, needle);
        if let Some(range) = found.get(active - before) {
            let layout = text.layout.as_ref()?;
            let at = layout.position_for_index(range.start)?;
            return Some((at.y, layout.line_height()));
        }
        before += found.len();
    }
    None
}
