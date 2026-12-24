/// An item of a terminal's menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum PaneCommand {
    Separator,
    Copy,
    Paste,
    SelectAll,
    Find,
    Clear,
    /// ⌃C to the program named so.
    Interrupt(String),
    /// Starts the program that has ended once more.
    Restart,
    NewTerminal,
    SplitRight,
    SplitDown,
    ClosePane,
    /// The pane is the only one: its tab closes with it.
    CloseTab,
}
