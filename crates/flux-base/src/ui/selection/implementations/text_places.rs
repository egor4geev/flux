use flux_agent::EntryId;
use gpui::Pixels;

use crate::model::selection::Drawn;

/// Where the text `index` of the message `entry` is `from_end` bytes before its end, and the
/// height of its lines. `None` while it isn't drawn.
pub fn place_from_end(
    drawn: &Drawn,
    entry: EntryId,
    index: usize,
    from_end: usize,
) -> Option<(gpui::Point<Pixels>, Pixels)> {
    let drawn = drawn.borrow();
    let layout = drawn.get(&entry)?.texts.get(index)?.layout.as_ref()?;
    let byte = layout.len().saturating_sub(from_end);
    Some((layout.position_for_index(byte)?, layout.line_height()))
}
