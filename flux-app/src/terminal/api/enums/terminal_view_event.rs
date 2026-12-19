use crate::terminal::api::TerminalLink;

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
    ///
    /// [`SpawnSpec::keep_on_exit`]: crate::terminal::api::SpawnSpec::keep_on_exit
    ProcessEnded(Option<i32>),
    /// ⌘-click on a link in the output.
    OpenLink(TerminalLink),
    /// Focus came into this terminal: its group makes it the active pane.
    Focused,
}
