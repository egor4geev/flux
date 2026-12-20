use std::cell::Cell;

use flux_agent::EntryId;
use gpui::Hsla;

use crate::base::model::selection::{Drawn, Point};

/// What a message's drawing needs to make its texts selectable: hands out the texts' indices,
/// marks the selected stretches, records the layouts.
pub struct Collect {
    pub(in crate::base::ui::selection) entry: EntryId,
    pub(in crate::base::ui::selection) frame: u64,
    pub(in crate::base::ui::selection) selected: Option<(Point, Point)>,
    pub(in crate::base::ui::selection) color: Hsla,
    pub(in crate::base::ui::selection) next: Cell<usize>,
    pub(in crate::base::ui::selection) drawn: Drawn,
}
