use flux_run::RunConfig;

use crate::run::api::RunRequest;
use crate::terminal::api::TerminalLink;

/// What the run panel asks of the window.
#[derive(Clone, Debug)]
pub(crate) enum RunPanelEvent {
    /// To run once more from the panel itself: the files of the project are saved before that.
    Run(Box<RunRequest>),
    /// A place in the code (a trace, a failed test), a folder or an address of the output.
    OpenLink(TerminalLink),
    /// Tests have other results: the marks in the code change.
    TestsChanged,
    /// The settings of a configuration, from the panel's button at a run that can't start.
    Configure(Box<RunConfig>),
    FocusEditor,
    Hide,
}
