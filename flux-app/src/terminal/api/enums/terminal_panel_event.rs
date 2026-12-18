use gpui::{Entity, SharedString};

use crate::terminal::TerminalGroup;
use crate::terminal::api::TerminalLink;

#[derive(Debug, Clone, PartialEq)]
pub enum TerminalPanelEvent {
    /// The last tab closed: the window hides the panel.
    Empty,
    /// ⌘-click on a link in a terminal.
    OpenLink(TerminalLink),
    /// A terminal tab from the editor area was dropped on the panel's tab strip at `index`: the
    /// window takes it out of the editor tabs and gives it to [`TerminalPanel::add_group`].
    ///
    /// [`TerminalPanel::add_group`]: crate::terminal::TerminalPanel::add_group
    MoveToPanel {
        group: Entity<TerminalGroup>,
        index: usize,
    },
    /// A new terminal's shell didn't start: the reason (also shown in the panel).
    ShellFailed(SharedString),
}
