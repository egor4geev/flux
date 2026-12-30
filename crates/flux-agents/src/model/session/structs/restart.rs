use gpui::Task;

use crate::model::session::HeldSend;

/// A restart waiting for the old backend process to end before starting at `resume_at`.
pub(in crate::model::session) struct Restart {
    pub(in crate::model::session) resume_at: Option<String>,
    /// The edited message, already in the chat; `None` once a Stop took it back.
    pub(in crate::model::session) input: Option<HeldSend>,
    /// Ends the old process if it doesn't go by itself.
    pub(in crate::model::session) wait: Option<Task<()>>,
}
