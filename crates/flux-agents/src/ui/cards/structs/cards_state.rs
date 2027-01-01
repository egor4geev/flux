use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::Arc;

use gpui::{Bounds, FocusHandle, Pixels};

use crate::model::cards::{CardState, Sight};
use flux_base::markdown::Block;
use flux_base::motion::Disclosure;

/// The cards' state in their chat: which card has the keyboard, the highlighted rows, the open
/// text fields, the chosen options of Claude's questions, the plan's Markdown.
#[derive(Default)]
pub struct CardsState {
    pub(in crate::ui::cards) cards: HashMap<String, CardState>,
    /// Where the chat was drawn: with a panel under it, it is much lower than the window.
    pub(crate) chat: Rc<Cell<Option<Bounds<Pixels>>>>,
    /// Where the last frame drew the end of the open card about a run, by its request.
    pub(in crate::ui::cards) sight: Rc<RefCell<Option<(String, Sight)>>>,
    /// A card has no room to spare: the strip over the message field gives way to it.
    pub(crate) crowded: bool,
    /// The card about a run is tight: the gaps around the cards shrink with its own.
    pub(in crate::ui::cards) tight: bool,
    /// The other questions are all in sight ("3 more questions").
    pub(in crate::ui::cards) all_folded: bool,
    /// The pending requests of the last frame: a new one takes the keyboard.
    pub(in crate::ui::cards) seen: HashSet<String>,
    /// The card the keys go to (a request id).
    pub(in crate::ui::cards) keyboard: Option<String>,
    pub(in crate::ui::cards) focus: Option<FocusHandle>,
    /// The question the user chose to answer with a message of their own.
    pub(in crate::ui::cards) asked: Option<String>,
    pub(in crate::ui::cards) tasks_collapsed: bool,
    /// The task list folding and unfolding under the user's click: the chevron turns, the rows
    /// drop into place.
    pub(in crate::ui::cards) tasks_disclosure: Disclosure<()>,
    /// The plans' Markdown by request, highlighted in the background.
    pub(in crate::ui::cards) plans: HashMap<String, Arc<Vec<Block>>>,
}
