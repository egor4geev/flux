use std::cell::Cell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;

use flux_run::{RunConfig, TestStatuses};
use gpui::{App, EntityId, FocusHandle, ScrollHandle, Task};

use crate::base::components as ui;
use crate::run::model::tabs::RunTabs;
use crate::run::ui::panel::{Handoff, RowMenu, RunBody, TestsList};

type CanDebug = Rc<dyn Fn(&RunConfig, &App) -> bool>;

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
    pub(in crate::run::ui::panel) focus_handle: FocusHandle,
    /// The tests of the project, for the button of the empty panel; none — it has no such
    /// configuration.
    pub(in crate::run::ui::panel) project_tests: Option<RunConfig>,

    /// Whether a test of the configuration can be debugged: the window knows.
    pub(in crate::run::ui::panel) can_debug: Option<CanDebug>,

    /// The titles of the chats whose agents have started the runs.
    pub(in crate::run::ui::panel) chats: HashMap<EntityId, String>,

    // --- The tests ---
    pub(in crate::run::ui::panel) lists: HashMap<u64, TestsList>,
    pub(in crate::run::ui::panel) list_focus: FocusHandle,
    /// How much of the panel's width the list has.
    pub(in crate::run::ui::panel) list_share: f32,
    pub(in crate::run::ui::panel) menu: Option<RowMenu>,
    /// How many times the tests of any run have changed.
    pub(in crate::run::ui::panel) changes: u64,
    /// Looking for the code of a test.
    pub(in crate::run::ui::panel) locating: Option<Task<()>>,
    pub(in crate::run::ui::panel) handoff: Handoff,

    // --- The frame ---
    /// The panel's width, as drawn last.
    pub(in crate::run::ui::panel) width: Rc<Cell<f32>>,
    pub(in crate::run::ui::panel) tabs_scroll: ScrollHandle,
    /// The tab the strip last scrolled to.
    pub(in crate::run::ui::panel) tab_in_sight: Option<u64>,
    pub(in crate::run::ui::panel) filters: Rc<ui::Segments>,
    pub(in crate::run::ui::panel) panes: Rc<ui::Segments>,
    /// The output on the screen is to be read from its beginning.
    pub(in crate::run::ui::panel) to_top: bool,
    /// The screen drawn in the last frame.
    pub(in crate::run::ui::panel) drawn: Option<EntityId>,
}
