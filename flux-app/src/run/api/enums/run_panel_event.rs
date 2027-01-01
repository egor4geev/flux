use flux_run::{RunConfig, TestId};
use gpui::EntityId;

use crate::run::api::{RunRequest, TestMessage};
use crate::terminal::api::TerminalLink;

/// What the run panel asks of the window.
#[derive(Clone, Debug)]
pub(crate) enum RunPanelEvent {
    /// To run once more from the panel itself: the files of the project are saved before that.
    Run(Box<RunRequest>),
    /// The user wants to look into this test of the configuration.
    Debug(Box<RunConfig>, TestId),
    /// A place in the code (a trace, a failed test), a folder or an address of the output.
    OpenLink(TerminalLink),
    /// Tests have other results: the marks in the code change.
    TestsChanged,
    /// The settings of a configuration, from the panel's button at a run that can't start.
    Configure(Box<RunConfig>),
    /// Where a failed test would go: the window answers with `RunPanel::set_agent`.
    AskAgent,
    /// A failed test goes to a chat; the window answers with `RunPanel::sent` or `refused`.
    SendToAgent(Box<TestMessage>),
    /// The chat of this session comes in front.
    OpenChat(EntityId),
    /// A line for the status bar.
    Say(String),
    FocusEditor,
    Hide,
}
