use crate::api::TerminalLink;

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
    /// [`SpawnSpec::keep_on_exit`]: crate::api::SpawnSpec::keep_on_exit
    ProcessEnded(Option<i32>),
    /// ⌘-click on a link in the output; in a hosted terminal a plain click.
    OpenLink(TerminalLink),
    /// Restart in a hosted terminal ([`SpawnSpec::hosted`]): its owner starts the program again.
    ///
    /// [`SpawnSpec::hosted`]: crate::api::SpawnSpec::hosted
    RestartRequested,
    /// Focus came into this terminal: its group makes it the active pane.
    Focused,
}
