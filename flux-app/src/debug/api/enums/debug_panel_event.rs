use flux_run::RunConfig;
use gpui::EntityId;

use crate::debug::api::BreakpointPlace;
use crate::terminal::api::TerminalLink;

/// What the debug panel asks of the window.
#[derive(Clone, Debug)]
pub(crate) enum DebugPanelEvent {
    /// The keyboard goes back to the code.
    FocusEditor,
    Hide,
    /// The code of the call in front, with the keyboard in it.
    OpenCode,
    Open(BreakpointPlace),
    OpenLink(TerminalLink),
    /// The window of run configurations, with this one.
    Configure(Box<RunConfig>),
    /// The project's file with debuggers.
    OpenSettings,
    /// The chat of the agent that debugs.
    OpenChat(EntityId),
    /// The user drives what the agent debugs.
    TakeOver,
    /// The agent drives it again.
    GiveBack,
}
