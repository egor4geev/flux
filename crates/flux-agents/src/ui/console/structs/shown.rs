use std::collections::HashSet;

use crate::model::console::{RowId, Section};

/// What the list showed in a frame — to tell a row that has just come from one that was there.
pub(in crate::ui::console) struct Shown {
    /// Each row's names in its group ([`row_names`](crate::model::console::row_names)).
    pub(in crate::ui::console) names: HashSet<(Section, RowId)>,
    /// "Now", "Recent", and "This Week" were open.
    pub(in crate::ui::console) open: (bool, bool, bool),
    /// The history had been read.
    pub(in crate::ui::console) history: bool,
}
