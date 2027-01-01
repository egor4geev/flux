use std::path::PathBuf;
use std::sync::Arc;

use flux_term::Transcript;
use gpui::SharedString;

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
    /// Another view shows the terminal (the run panel), not a tab of the terminals: its menu has no
    /// tabs and splits, links open on a plain click, and starting again is up to that view
    /// ([`TerminalViewEvent::RestartRequested`]).
    ///
    /// [`TerminalViewEvent::RestartRequested`]: crate::api::TerminalViewEvent::RestartRequested
    pub hosted: bool,
    /// Takes what the program prints as plain text, for its owner to read; none — only the screen
    /// has it.
    pub transcript: Option<Transcript>,
}
