use std::time::Instant;

use flux_run::TestFilter;

/// What the rows of a list were made of: they are made once more when any of it changes, not with
/// every frame.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::run::ui::panel) struct RowsKey {
    pub(in crate::run::ui::panel) run: Option<Instant>,
    /// How many times the tests of the run have changed.
    pub(in crate::run::ui::panel) changes: u64,
    pub(in crate::run::ui::panel) filter: TestFilter,
    pub(in crate::run::ui::panel) query: String,
    /// How many times a group was closed or opened.
    pub(in crate::run::ui::panel) folds: u64,
}
