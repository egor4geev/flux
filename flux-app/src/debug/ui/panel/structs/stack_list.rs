use std::collections::{HashMap, HashSet};

use flux_dap::ThreadId;
use gpui::{FocusHandle, UniformListScrollHandle};

/// The threads and the calls as the user looks at them.
pub(in crate::debug::ui::panel) struct StackList {
    /// The threads opened or closed by hand; the one in front is open by itself.
    pub(in crate::debug::ui::panel) open: HashMap<ThreadId, bool>,
    /// The folds of library calls that are open, by the names of their first calls.
    pub(in crate::debug::ui::panel) unfolded: HashSet<String>,
    /// The row the keyboard is at, when it isn't the call in front.
    pub(in crate::debug::ui::panel) at: Option<usize>,
    pub(in crate::debug::ui::panel) scroll: UniformListScrollHandle,
    pub(in crate::debug::ui::panel) focus: FocusHandle,
}
