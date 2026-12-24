use std::path::PathBuf;

use crate::agents::console::SessionRef;
use crate::frame::start_screen::AgentTask;

/// What the start page asks of its window.
#[derive(Clone)]
pub(crate) enum StartPageEvent {
    /// Start the task in its project; the page waits for the answer
    /// ([`StartPage::sent`](super::super::StartPage::sent) or
    /// [`StartPage::failed`](super::super::StartPage::failed)).
    Send(AgentTask),
    OpenChat {
        /// The chat's project; `None` — one of this window, which has none.
        root: Option<PathBuf>,
        chat: SessionRef,
    },
    OpenInNewWindow(PathBuf),
    /// Choose a folder with the system's dialog, and open it.
    PickProject,
    /// The form of a new project.
    NewProject,
    /// The project is out of the recent ones.
    Forgotten(PathBuf),
    /// Back to what is under the page.
    Leave,
}
