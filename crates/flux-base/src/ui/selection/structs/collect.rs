use std::cell::Cell;

use flux_agent::EntryId;
use gpui::Hsla;

use crate::model::selection::{Drawn, Point};

/// What a message's drawing needs to make its texts selectable: hands out the texts' indices,
/// marks the selected stretches, records the layouts.
pub struct Collect {
    pub(in crate::ui::selection) entry: EntryId,
    pub(in crate::ui::selection) frame: u64,
    pub(in crate::ui::selection) selected: Option<(Point, Point)>,
    pub(in crate::ui::selection) color: Hsla,
    pub(in crate::ui::selection) next: Cell<usize>,
    pub(in crate::ui::selection) drawn: Drawn,
}
