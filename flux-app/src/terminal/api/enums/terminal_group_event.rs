use gpui::SharedString;

use crate::terminal::api::TerminalLink;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TerminalGroupEvent {
    /// The tab label may have changed: a pane's process or directory, or the active pane.
    TitleChanged,
    /// The bell rang in one of the panes.
    Bell,
    /// ⌘-click on a link in one of the panes.
    OpenLink(TerminalLink),
    /// The last pane is gone (its shell exited, or it was closed): the tab goes away.
    Empty,
    /// A new pane's shell didn't start: the reason (also shown in the group).
    ShellFailed(SharedString),
}
