//! The drawn text store and the ranges selected in it.

use std::cell::RefCell;
use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;

use flux_agent::EntryId;

use crate::base::model::selection::{Point, Selection, Texts};

/// The selected bytes of the text `index` (of `len` bytes) under the selection `start..end`.
pub(in crate::base) fn range_in(
    start: Point,
    end: Point,
    index: usize,
    len: usize,
) -> Option<Range<usize>> {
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
