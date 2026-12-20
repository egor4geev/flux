use flux_agent::EntryId;
use gpui::{AnyElement, TextLayout};

use crate::base::model::selection::Drawn;

/// A text's element that records its layout in the store after it is laid out.
pub(in crate::base::ui::selection) struct Registered {
    pub(in crate::base::ui::selection) element: AnyElement,
    pub(in crate::base::ui::selection) layout: TextLayout,
    pub(in crate::base::ui::selection) entry: EntryId,
    pub(in crate::base::ui::selection) frame: u64,
    pub(in crate::base::ui::selection) index: usize,
    pub(in crate::base::ui::selection) drawn: Drawn,
}
