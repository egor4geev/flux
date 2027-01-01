use gpui::{Entity, EntityId, Subscription};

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
    /// The session made for a failed test: its chat opens without coming in front.
    pub(in crate::workspace) quiet_chat: Option<EntityId>,
    /// The agents, while the card of a failed test is open: whether they can take it.
    pub(in crate::workspace) agents: Option<Subscription>,
}
