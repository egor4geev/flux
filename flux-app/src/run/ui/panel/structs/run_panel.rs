use std::collections::HashMap;
use std::path::PathBuf;

use flux_run::TestStatuses;
use gpui::{FocusHandle, Task, UniformListScrollHandle};

use crate::base::components as ui;
use crate::run::model::tabs::RunTabs;
use crate::run::ui::panel::RunBody;

/// The run panel: the runs of the window's project and their processes.
pub(crate) struct RunPanel {
    pub(in crate::run::ui::panel) root: Option<PathBuf>,
    pub(in crate::run::ui::panel) tabs: RunTabs,
    pub(in crate::run::ui::panel) bodies: HashMap<u64, RunBody>,
    /// The runs being prepared.
    pub(in crate::run::ui::panel) starting: HashMap<u64, Task<()>>,
    /// How the tests of the project ended last, whichever run they were in: for the marks in the
    /// code.
    pub(in crate::run::ui::panel) results: TestStatuses,
    /// Redraws the times while something runs.
    pub(in crate::run::ui::panel) ticking: Option<Task<()>>,
    pub(in crate::run::ui::panel) height: ui::BottomIslandHeight,
    pub(in crate::run::ui::panel) resizing: bool,
    pub(in crate::run::ui::panel) list: UniformListScrollHandle,
    pub(in crate::run::ui::panel) focus_handle: FocusHandle,
}
