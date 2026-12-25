use std::collections::HashMap;

use flux_plugin::api::ui::TreeRow;
use gpui::{ListState, UniformListScrollHandle};

use crate::base::motion::Disclosure;
use crate::model::view::{Arrival, Visible};

/// A tree's rows and what the user did to them: expanded rows and the selection by key, the
/// scroll.
pub(crate) struct TreeState {
    pub(crate) rows: Vec<TreeRow>,
    /// Children of each row, in the plugin's order.
    pub(in crate::model::view) children: Vec<Vec<usize>>,
    pub(in crate::model::view) roots: Vec<usize>,
    /// The parent of each row.
    pub(in crate::model::view) parents: Vec<Option<usize>>,
    /// What is drawn: the rows under expanded parents, depth first.
    pub(crate) visible: Vec<Visible>,
    /// Expanded or not, by key: the plugin's `expanded` when the key is first seen, then the
    /// user's choice.
    pub(in crate::model::view) expanded: HashMap<String, bool>,
    /// The rows the user expands and collapses: their chevrons turn, the rows they show unfold.
    pub(crate) disclosure: Disclosure<String>,
    /// The rows that came with a later view, by key, until they have settled.
    pub(crate) arrivals: HashMap<String, Arrival>,
    /// The tree's place among the view's trees — a board's column — as of the last view.
    pub(in crate::model::view) column: usize,
    pub(crate) selected: Option<String>,
    pub(crate) scroll: UniformListScrollHandle,
    /// The list of rows as tall as their texts (`look::wrapped`, API 0.12), in place of the one
    /// with rows of one height.
    pub(crate) list: ListState,
    /// Every row is as tall as its texts need.
    pub(crate) wrapped: bool,
    /// The top rows with children are headings: always open, not to be chosen.
    pub(crate) headings: bool,
    /// The rows are cards (`tree-spec.cards`).
    pub(crate) cards: bool,
    /// Rows of two lines, as a list of chats (`tree-spec.two-line`, API 0.5).
    pub(crate) two_line: bool,
    /// Some row has tags, some has buttons: every card leaves room for them.
    pub(in crate::model::view) has_tags: bool,
    pub(crate) has_actions: bool,
    /// Some row has an avatar or an icon.
    pub(crate) has_pictures: bool,
}
