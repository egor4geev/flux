//! What the terminal hands the rest of the window: the events of a terminal, a tab and the panel,
//! where a ⌘-clicked link leads, how a plugin's terminal starts, and a tab being dragged.

use std::path::PathBuf;
use std::sync::Arc;

use gpui::{Entity, SharedString};

use crate::terminal::TerminalGroup;

/// Where a ⌘-click in the output leads, already checked against the filesystem.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TerminalLink {
    /// A file, with the 1-based line and column if the output had them.
    File {
        path: PathBuf,
        line: Option<u32>,
        column: Option<u32>,
    },
    Directory(PathBuf),
    Url(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TerminalViewEvent {
    /// The tab label may have changed: the title, the foreground process, the directory.
    TitleChanged,
    /// The bell rang (BEL).
    Bell,
    /// The shell exited: the pane goes away.
    Exited,
    /// The program ended, with its exit code (none — a signal): a plugin that started it hears of
    /// it. Comes before `Exited`; a pane that stays ([`SpawnSpec::keep_on_exit`]) gets only this.
    ProcessEnded(Option<i32>),
    /// ⌘-click on a link in the output.
    OpenLink(TerminalLink),
    /// Focus came into this terminal: its group makes it the active pane.
    Focused,
}

/// How a terminal starts: the user's shell by default; a plugin's terminal (part 8.2) also gets a
/// command, more environment, a title, its pane kept after the end, and its owner.
#[derive(Debug, Clone, Default)]
pub struct SpawnSpec {
    /// The program and its arguments; none — the user's login shell.
    pub command: Option<(String, Vec<String>)>,
    pub cwd: Option<PathBuf>,
    /// Added to the environment.
    pub env: Vec<(String, String)>,
    /// The tab's label instead of the foreground process.
    pub title: Option<SharedString>,
    /// The pane stays when its program ends, with a line about how it ended (a command's output is
    /// what the user wants to read) instead of closing.
    pub keep_on_exit: bool,
    /// The plugin that opened it: it may type into it, show and close it, and hears when it ends.
    pub plugin: Option<Arc<str>>,
}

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

/// A terminal tab being dragged: between the panel's tab strip and the editor's. It is also the
/// label next to the pointer.
#[derive(Clone)]
pub struct DraggedTerminal {
    pub group: Entity<TerminalGroup>,
    pub title: SharedString,
}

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
