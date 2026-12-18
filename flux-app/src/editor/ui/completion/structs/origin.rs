use flux_core::{ChangeSet, Rope};

/// The text a request was made for, and the changes since: maps positions of the answer to the
/// current text.
#[derive(Clone)]
pub(in crate::editor::ui::completion) struct Origin {
    pub(in crate::editor::ui::completion) text: Rope,
    pub(in crate::editor::ui::completion) changes: Vec<ChangeSet>,
}
