use flux_plugin::api::ui::Suggestion;
use gpui::{ScrollHandle, Task};

use crate::ui::conversation::suggest::Token;

/// The state of the list.
#[derive(Default)]
pub(in crate::ui::conversation) struct Suggest {
    pub(in crate::ui::conversation::suggest) token: Option<Token>,
    pub(in crate::ui::conversation::suggest) items: Vec<Suggestion>,
    /// The chosen item, by its key: it stays chosen while the list changes.
    pub(in crate::ui::conversation::suggest) selected: Option<String>,
    /// Esc closed the list for the word that starts here.
    pub(in crate::ui::conversation::suggest) dismissed: Option<usize>,
    pub(in crate::ui::conversation::suggest) timer: Option<Task<()>>,
    pub(in crate::ui::conversation::suggest) scroll: ScrollHandle,
}
