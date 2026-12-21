#[cfg(doc)]
use crate::workspace::windows::confirm_processes;

/// What closing a window asks about the commands running in its terminals and Claude at work.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::workspace) enum Processes {
    /// The window closes: "Close the window?".
    CloseWindow,
    /// Another project opens in the window: "Close the project?".
    CloseProject,
    /// Flux quits and has asked once for every window ([`confirm_processes`]).
    Asked,
}
