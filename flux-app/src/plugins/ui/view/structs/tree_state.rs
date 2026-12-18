use std::collections::HashMap;

use flux_plugin::api::ui::TreeRow;
use gpui::UniformListScrollHandle;

use crate::base::motion::Disclosure;
use crate::plugins::ui::view::{Arrival, Visible};

/// A tree's rows and what the user did to them: expanded rows and the selection by key, the
/// scroll.
pub(in crate::plugins::ui::view) struct TreeState {
    pub(in crate::plugins::ui::view) rows: Vec<TreeRow>,
    /// Children of each row, in the plugin's order.
    pub(in crate::plugins::ui::view) children: Vec<Vec<usize>>,
    pub(in crate::plugins::ui::view) roots: Vec<usize>,
    /// The parent of each row.
    pub(in crate::plugins::ui::view) parents: Vec<Option<usize>>,
    /// What is drawn: the rows under expanded parents, depth first.
    pub(in crate::plugins::ui::view) visible: Vec<Visible>,
    /// Expanded or not, by key: the plugin's `expanded` when the key is first seen, then the
    /// user's choice.
    pub(in crate::plugins::ui::view) expanded: HashMap<String, bool>,
    /// The rows the user expands and collapses: their chevrons turn, the rows they show unfold.
    pub(in crate::plugins::ui::view) disclosure: Disclosure<String>,
    /// The rows that came with a later view, by key, until they have settled.
    pub(in crate::plugins::ui::view) arrivals: HashMap<String, Arrival>,
    /// The tree's place among the view's trees — a board's column — as of the last view.
    pub(in crate::plugins::ui::view) column: usize,
    pub(in crate::plugins::ui::view) selected: Option<String>,
    pub(in crate::plugins::ui::view) scroll: UniformListScrollHandle,
    /// The rows are cards (`tree-spec.cards`).
    pub(in crate::plugins::ui::view) cards: bool,
    /// Rows of two lines, as a list of chats (`tree-spec.two-line`, API 0.5).
    pub(in crate::plugins::ui::view) two_line: bool,
    /// Some row has tags, some has buttons: every card leaves room for them.
    pub(in crate::plugins::ui::view) has_tags: bool,
    pub(in crate::plugins::ui::view) has_actions: bool,
}
