/// What happened in the terminal, for the UI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TerminalEvent {
    /// The screen changed: redraw. Coalesced: at most one is waiting until it is received.
    Wakeup,
    /// The program set the title (OSC 0, 2); `None` — reset it.
    Title(Option<String>),
    Bell,
    /// The program put text on the clipboard (OSC 52).
    Clipboard(String),
    /// The program exited; its code, if it exited normally. Nothing follows.
    Exit(Option<i32>),
}
