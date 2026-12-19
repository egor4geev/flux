use std::collections::HashSet;

use crate::agents::model::console::{RowId, Section};

/// What the list showed in a frame — to tell a row that has just come from one that was there.
pub(in crate::agents::ui::console) struct Shown {
    /// Each row's names in its group ([`row_names`](crate::agents::model::console::row_names)).
    pub(in crate::agents::ui::console) names: HashSet<(Section, RowId)>,
    /// "Recent" and "This Week" were open.
    pub(in crate::agents::ui::console) open: (bool, bool),
    /// The history had been read.
    pub(in crate::agents::ui::console) history: bool,
}
