/// What a terminal's menu depends on.
#[derive(Debug, Clone, Default)]
pub(crate) struct PaneState {
    pub(crate) selection: bool,
    /// The clipboard has a text.
    pub(crate) clipboard: bool,
    /// The program running in the shell.
    pub(crate) running: Option<String>,
    /// The shell or the command has ended; the pane shows how.
    pub(crate) ended: bool,
    /// The tab is split.
    pub(crate) split: bool,
    /// Another view shows the terminal: it has no tab of its own.
    pub(crate) hosted: bool,
    /// Only a text is shown: there is no program to type to.
    pub(crate) display: bool,
}
