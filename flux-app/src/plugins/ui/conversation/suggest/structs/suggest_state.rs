use flux_plugin::api::ui::Suggestion;
use gpui::{ScrollHandle, Task};

use crate::plugins::ui::conversation::suggest::Token;

/// The state of the list.
#[derive(Default)]
pub(in crate::plugins::ui::conversation) struct Suggest {
    pub(in crate::plugins::ui::conversation::suggest) token: Option<Token>,
    pub(in crate::plugins::ui::conversation::suggest) items: Vec<Suggestion>,
    /// The chosen item, by its key: it stays chosen while the list changes.
    pub(in crate::plugins::ui::conversation::suggest) selected: Option<String>,
    /// Esc closed the list for the word that starts here.
    pub(in crate::plugins::ui::conversation::suggest) dismissed: Option<usize>,
    pub(in crate::plugins::ui::conversation::suggest) timer: Option<Task<()>>,
    pub(in crate::plugins::ui::conversation::suggest) scroll: ScrollHandle,
}
