use std::collections::HashSet;
use std::path::PathBuf;

use flux_dap::BreakpointId;
use gpui::{Entity, FocusHandle, Subscription, Task, UniformListScrollHandle};

use crate::debug::Debugger;
use crate::debug::model::breakpoint_rows::BreakpointRow;
use crate::debug::ui::breakpoints_list::OpenSettings;

/// The list of the project's breakpoints.
pub(crate) struct BreakpointsList {
    pub(in crate::debug::ui::breakpoints_list) debugger: Entity<Debugger>,
    pub(in crate::debug::ui::breakpoints_list) rows: Vec<BreakpointRow>,
    pub(in crate::debug::ui::breakpoints_list) selected: Option<BreakpointId>,
    /// The files that aren't on the disk any more, looked for in the background.
    pub(in crate::debug::ui::breakpoints_list) missing: HashSet<PathBuf>,
    pub(in crate::debug::ui::breakpoints_list) looking: Option<Task<()>>,
    /// In a column of the debug panel, under a tab that names it: there is little room.
    pub(in crate::debug::ui::breakpoints_list) compact: bool,
    /// "Remove All" was pressed: the question is in its place.
    pub(in crate::debug::ui::breakpoints_list) asks_to_clear: bool,
    pub(in crate::debug::ui::breakpoints_list) settings: Option<OpenSettings>,
    pub(in crate::debug::ui::breakpoints_list) scroll: UniformListScrollHandle,
    pub(in crate::debug::ui::breakpoints_list) focus: FocusHandle,
    pub(in crate::debug::ui::breakpoints_list) _changed: Subscription,
}
