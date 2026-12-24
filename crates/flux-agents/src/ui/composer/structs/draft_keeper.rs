use gpui::Task;

use crate::model::drafts::DraftKey;

/// Keeps what is typed in a chat's field while the chat is closed and across a restart.
pub(in crate::ui::composer) struct DraftKeeper {
    /// The project's folder.
    pub(in crate::ui::composer) root: String,
    /// The draft as the file has it; `None` — nothing of this field is there.
    pub(in crate::ui::composer) kept: Option<(DraftKey, String)>,
    /// The id a new chat's draft goes by.
    pub(in crate::ui::composer) id: Option<String>,
    /// The next write, a moment after the last key.
    pub(in crate::ui::composer) write: Option<Task<()>>,
}
