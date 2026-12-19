use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use gpui::FocusHandle;

use crate::agents::model::cards::CardState;
use crate::base::markdown::Block;
use crate::base::motion::Disclosure;

/// The cards' state in their chat: which card has the keyboard, the highlighted rows, the open
/// text fields, the chosen options of Claude's questions, the plan's Markdown.
#[derive(Default)]
pub struct CardsState {
    pub(in crate::agents::ui::cards) cards: HashMap<String, CardState>,
    /// The pending requests of the last frame: a new one takes the keyboard.
    pub(in crate::agents::ui::cards) seen: HashSet<String>,
    /// The card the keys go to (a request id).
    pub(in crate::agents::ui::cards) keyboard: Option<String>,
    pub(in crate::agents::ui::cards) focus: Option<FocusHandle>,
    pub(in crate::agents::ui::cards) tasks_collapsed: bool,
    /// The task list folding and unfolding under the user's click: the chevron turns, the rows
    /// drop into place.
    pub(in crate::agents::ui::cards) tasks_disclosure: Disclosure<()>,
    /// The plans' Markdown by request, highlighted in the background.
    pub(in crate::agents::ui::cards) plans: HashMap<String, Arc<Vec<Block>>>,
}
