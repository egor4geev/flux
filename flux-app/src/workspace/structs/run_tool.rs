use gpui::Entity;

use crate::run::api::MarkClicked;
use crate::run::{RunMarks, RunPanel, RunToolbarState};

/// Running in the window: the capsule of the title bar, the panel with the runs, the marks ▶ in the
/// code.
pub(in crate::workspace) struct RunTool {
    /// The capsule: the configurations and the run it shows.
    pub(in crate::workspace) toolbar: RunToolbarState,
    /// The panel (⌘4), over the Git window and the terminals: it has the runs whether it shows or
    /// not.
    pub(in crate::workspace) panel: Entity<RunPanel>,
    pub(in crate::workspace) open: bool,
    pub(in crate::workspace) marks: Entity<RunMarks>,
    /// The mark whose menu was opened last.
    pub(in crate::workspace) clicked: Option<MarkClicked>,
}
