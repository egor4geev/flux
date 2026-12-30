use std::collections::HashSet;
use std::rc::Rc;

use flux_run::{TestFilter, TestId, TestRow};
use gpui::{Entity, Subscription, UniformListScrollHandle};

use crate::base::input::TextInput;
use crate::run::ui::panel::RowsKey;

/// The list of a tab's tests: what is let through, what is closed, where it is scrolled.
pub(in crate::run::ui::panel) struct TestsList {
    pub(in crate::run::ui::panel) filter: TestFilter,
    pub(in crate::run::ui::panel) search: Entity<TextInput>,
    /// The hint of the search is the long one.
    pub(in crate::run::ui::panel) whole_hint: bool,
    pub(in crate::run::ui::panel) _typing: Subscription,
    pub(in crate::run::ui::panel) folded: HashSet<TestId>,
    pub(in crate::run::ui::panel) folds: u64,
    pub(in crate::run::ui::panel) rows: Rc<Vec<TestRow>>,
    pub(in crate::run::ui::panel) key: Option<RowsKey>,
    /// The keyboard is at this group; none — at the test whose output is shown.
    pub(in crate::run::ui::panel) group: Option<TestId>,
    /// The test the list last came to by itself, so that it doesn't once more.
    pub(in crate::run::ui::panel) shown: Option<TestId>,
    /// In a narrow panel: the output is in front, not the list.
    pub(in crate::run::ui::panel) output_in_front: bool,
    pub(in crate::run::ui::panel) scroll: UniformListScrollHandle,
}
