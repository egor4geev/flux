use flux_agent::EntryId;
use gpui::{AnyElement, TextLayout};

use crate::model::selection::Drawn;

/// A text's element that records its layout in the store after it is laid out.
pub(in crate::ui::selection) struct Registered {
    pub(in crate::ui::selection) element: AnyElement,
    pub(in crate::ui::selection) layout: TextLayout,
    pub(in crate::ui::selection) entry: EntryId,
    pub(in crate::ui::selection) frame: u64,
    pub(in crate::ui::selection) index: usize,
    pub(in crate::ui::selection) drawn: Drawn,
}
