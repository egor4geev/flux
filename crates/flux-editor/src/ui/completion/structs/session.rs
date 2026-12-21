use std::cell::Cell;
use std::time::Instant;

use flux_core::Selection;
use gpui::{Subscription, Task, UniformListScrollHandle};

use crate::model::completion::{ItemList, Match, Source};
use crate::ui::completion::{Placement, Request};
use flux_base::popup::Side;

pub(in crate::ui::completion) struct Session {
    pub(in crate::ui::completion) sources: Vec<Source>,
    /// Where the completed word starts, in current coordinates.
    pub(in crate::ui::completion) word_start: usize,
    /// The character before `word_start` at the start: if an edit changes it (the trigger `.` is
    /// deleted), the session ends.
    pub(in crate::ui::completion) before_start: Option<char>,
    /// The text from `word_start` to the cursor, as last filtered by.
    pub(in crate::ui::completion) query: String,
    pub(in crate::ui::completion) list: Option<ItemList>,
    /// The request in flight; dropping it cancels the request.
    pub(in crate::ui::completion) request: Option<Request>,
    pub(in crate::ui::completion) matches: Vec<Match>,
    pub(in crate::ui::completion) selected: usize,
    pub(in crate::ui::completion) scroll: UniformListScrollHandle,
    /// The selection after the last edit: a change without an edit means the cursor moved away.
    pub(in crate::ui::completion) selection: Selection,
    /// The text changed since the last refresh.
    pub(in crate::ui::completion) edited: bool,
    /// An edit away from the cursors (undo elsewhere, a replacement): the session ends.
    pub(in crate::ui::completion) foreign: bool,
    /// Resolving and preparing the documentation of the selected item: `(list id, item)`.
    pub(in crate::ui::completion) details: Option<((u64, usize), Task<()>)>,
    pub(in crate::ui::completion) next_list_id: u64,
    /// When the menu was first drawn — it pops in once a session, not again as the list narrows
    /// or comes back after a moment without matches — and the side of the word it is on.
    pub(in crate::ui::completion) appeared: Cell<Option<(Instant, Side)>>,
    /// Where the menu was drawn in the last frame (`None` — it wasn't): where it fades out.
    pub(in crate::ui::completion) placed: Cell<Option<Placement>>,
    pub(in crate::ui::completion) _subscriptions: [Subscription; 2],
}
