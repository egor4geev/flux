use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::Instant;

use flux_search::SearchQuery;
use gpui::{Entity, Subscription, Task, WeakEntity};

use crate::base::input::TextInput;
use crate::editor::Editor;
use crate::editor::ui::find_bar::Status;

/// The window's find bar: one per Workspace, works with the active tab.
pub struct FindBar {
    pub(in crate::editor::ui::find_bar) open: bool,
    /// The bar slides down from under the tabs as it opens and back up as it closes (`motion`):
    /// how much of it shows, from and to, since when. Closed, it is drawn without input until it
    /// has slid away; the focus has left it already.
    pub(in crate::editor::ui::find_bar) reveal: (f32, f32, Instant),
    /// The bar's height as last laid out: how far it slides.
    pub(in crate::editor::ui::find_bar) height: Rc<Cell<f32>>,
    pub(in crate::editor::ui::find_bar) replace_open: bool,
    /// The Replace row unfolds under the find row and folds back up ([`motion::SMOOTH`](crate::base::motion::SMOOTH), as the
    /// bar slides): how much of it shows, from and to, since when; the chevron turns with it.
    pub(in crate::editor::ui::find_bar) replace_reveal: (f32, f32, Instant),
    /// The Replace row's height as last laid out: how far it unfolds.
    pub(in crate::editor::ui::find_bar) replace_height: Rc<Cell<f32>>,
    pub(in crate::editor::ui::find_bar) query: Entity<TextInput>,
    pub(in crate::editor::ui::find_bar) replacement: Entity<TextInput>,
    pub(in crate::editor::ui::find_bar) case_sensitive: bool,
    pub(in crate::editor::ui::find_bar) whole_word: bool,
    pub(in crate::editor::ui::find_bar) regex: bool,
    pub(in crate::editor::ui::find_bar) editor: Option<WeakEntity<Editor>>,
    pub(in crate::editor::ui::find_bar) editor_subscription: Option<Subscription>,
    pub(in crate::editor::ui::find_bar) status: Status,
    /// The query of the last search that was started: a repeated Changed with the same text doesn't
    /// search again.
    pub(in crate::editor::ui::find_bar) searched: Option<SearchQuery>,
    /// The number of the last search: results of earlier ones are discarded.
    pub(in crate::editor::ui::find_bar) generation: u64,
    pub(in crate::editor::ui::find_bar) cancel: Arc<AtomicBool>,
    pub(in crate::editor::ui::find_bar) search_task: Option<Task<()>>,
    pub(in crate::editor::ui::find_bar) replace_task: Option<Task<()>>,
    /// The count of edits to the active document since it became active: "replace all" is applied
    /// only if that count didn't grow during the background computation.
    pub(in crate::editor::ui::find_bar) edits: u64,
    /// After "replace": the position from which to select a match when fresh results arrive.
    pub(in crate::editor::ui::find_bar) select_from: Option<usize>,
    pub(in crate::editor::ui::find_bar) _subscriptions: Vec<Subscription>,
}
