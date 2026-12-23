use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::Instant;

use flux_search::FileMatches;
use gpui::{Entity, FocusHandle, Subscription, Task, UniformListScrollHandle};

use crate::base::input::TextInput;
use crate::base::motion;
use crate::search::model::project_search::{NamedFiles, Row, Status};
use crate::search::ui::project_search::Preview;

/// The project search window: one per Workspace; the query and results persist while it is hidden.
pub struct ProjectSearch {
    pub(in crate::search::ui::project_search) root: Option<PathBuf>,
    pub(in crate::search::ui::project_search) open: bool,
    pub(in crate::search::ui::project_search) query: Entity<TextInput>,
    /// Which files to look in: globs separated by commas.
    pub(in crate::search::ui::project_search) mask: Entity<TextInput>,
    pub(in crate::search::ui::project_search) case_sensitive: bool,
    pub(in crate::search::ui::project_search) whole_word: bool,
    pub(in crate::search::ui::project_search) regex: bool,
    /// Files with matches, in path order.
    pub(in crate::search::ui::project_search) results: Vec<FileMatches>,
    /// Collapsed files (paths relative to the root): only their headers are visible.
    pub(in crate::search::ui::project_search) collapsed: HashSet<PathBuf>,
    /// A file's chevron turning and its rows unfolding when the user expands or collapses it.
    pub(in crate::search::ui::project_search) disclosure: motion::Disclosure<PathBuf>,
    /// When the window was last closed: it fades out ([`motion::EXIT`]), drawn but taking no
    /// input ([`ProjectSearch::present`]).
    pub(in crate::search::ui::project_search) closed: Option<Instant>,
    /// Flat list for rendering: a file header, then its rows (for expanded files).
    pub(in crate::search::ui::project_search) rows: Vec<Row>,
    /// How many matches and files have arrived so far, for the status during the search.
    pub(in crate::search::ui::project_search) found: (usize, usize),
    /// The selected match row (index into `rows`).
    pub(in crate::search::ui::project_search) selected: Option<usize>,
    /// The user picked the row (arrows, click): when new results arrive, the selection stays on it.
    /// Otherwise the first match in the list is selected.
    pub(in crate::search::ui::project_search) selection_pinned: bool,
    pub(in crate::search::ui::project_search) status: Status,
    /// Cancellation flag of the search in progress.
    pub(in crate::search::ui::project_search) cancel: Arc<AtomicBool>,
    /// The pause, the search, and receiving the results; dropping the task cancels it.
    pub(in crate::search::ui::project_search) search: Option<Task<()>>,
    /// The window opened again with the query it had: the search is repeated, and what it finds
    /// gathers here while the last results stay, to take their place at once.
    pub(in crate::search::ui::project_search) refresh: Option<(Vec<FileMatches>, (usize, usize))>,
    /// Where the keyboard was before the window opened; closing it gives the keyboard back.
    pub(in crate::search::ui::project_search) previous_focus: Option<FocusHandle>,
    pub(in crate::search::ui::project_search) scroll: UniformListScrollHandle,
    pub(in crate::search::ui::project_search) preview: Preview,
    /// The query as a single line, for the explanations in the empty list (updated on render).
    pub(in crate::search::ui::project_search) last_query: String,
    /// There is a file mask (updated on render, for the same explanations).
    pub(in crate::search::ui::project_search) masked: bool,
    /// Files by name, above the text found (part 10.4).
    pub(in crate::search::ui::project_search) named: NamedFiles,
    pub(in crate::search::ui::project_search) _subscriptions: [Subscription; 2],
}
