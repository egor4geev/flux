use std::cell::Cell;
use std::time::Instant;

use flux_core::Selection;
use gpui::{Subscription, Task, UniformListScrollHandle};

use crate::base::popup::Side;
use crate::editor::model::completion::{ItemList, Match, Source};
use crate::editor::ui::completion::{Placement, Request};

pub(in crate::editor::ui::completion) struct Session {
    pub(in crate::editor::ui::completion) sources: Vec<Source>,
    /// Where the completed word starts, in current coordinates.
    pub(in crate::editor::ui::completion) word_start: usize,
    /// The character before `word_start` at the start: if an edit changes it (the trigger `.` is
    /// deleted), the session ends.
    pub(in crate::editor::ui::completion) before_start: Option<char>,
    /// The text from `word_start` to the cursor, as last filtered by.
    pub(in crate::editor::ui::completion) query: String,
    pub(in crate::editor::ui::completion) list: Option<ItemList>,
    /// The request in flight; dropping it cancels the request.
    pub(in crate::editor::ui::completion) request: Option<Request>,
    pub(in crate::editor::ui::completion) matches: Vec<Match>,
    pub(in crate::editor::ui::completion) selected: usize,
    pub(in crate::editor::ui::completion) scroll: UniformListScrollHandle,
    /// The selection after the last edit: a change without an edit means the cursor moved away.
    pub(in crate::editor::ui::completion) selection: Selection,
    /// The text changed since the last refresh.
    pub(in crate::editor::ui::completion) edited: bool,
    /// An edit away from the cursors (undo elsewhere, a replacement): the session ends.
    pub(in crate::editor::ui::completion) foreign: bool,
    /// Resolving and preparing the documentation of the selected item: `(list id, item)`.
    pub(in crate::editor::ui::completion) details: Option<((u64, usize), Task<()>)>,
    pub(in crate::editor::ui::completion) next_list_id: u64,
    /// When the menu was first drawn — it pops in once a session, not again as the list narrows
    /// or comes back after a moment without matches — and the side of the word it is on.
    pub(in crate::editor::ui::completion) appeared: Cell<Option<(Instant, Side)>>,
    /// Where the menu was drawn in the last frame (`None` — it wasn't): where it fades out.
    pub(in crate::editor::ui::completion) placed: Cell<Option<Placement>>,
    pub(in crate::editor::ui::completion) _subscriptions: [Subscription; 2],
}
