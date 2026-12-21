use std::collections::HashSet;

/// The messages selected, while selecting.
#[derive(Debug, Default)]
pub(in crate::ui::conversation) struct Selecting {
    pub(in crate::ui::conversation) chosen: HashSet<String>,
    /// The message clicked last: a ⇧-click selects the run from it.
    pub(in crate::ui::conversation::selecting) anchor: Option<String>,
}
