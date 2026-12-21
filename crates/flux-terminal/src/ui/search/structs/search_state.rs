use std::time::{Duration, Instant};

use flux_term::{SearchMatch, SearchOptions};
use gpui::{Entity, Subscription, Task};

use crate::ui::search::Status;
use flux_base::input::TextInput;

/// The search in one terminal: the bar while it is open, and what it found. The element draws
/// `matches` (in grid coordinates, kept fresh as output arrives) and the `active` one brighter.
#[derive(Default)]
pub struct SearchState {
    pub(in crate::ui::search) open: bool,
    /// When the bar last opened: its drawing slides in.
    pub(in crate::ui::search) opened: Option<Instant>,
    /// The bar has just opened: the first search waits until the grid has made room for it.
    pub(in crate::ui::search) opening: bool,
    /// The query field, created when the bar first opens; it keeps the query between openings.
    pub(in crate::ui::search) query: Option<Entity<TextInput>>,
    pub(in crate::ui::search) case_sensitive: bool,
    pub(in crate::ui::search) whole_word: bool,
    pub(in crate::ui::search) regex: bool,
    pub(in crate::ui::search) status: Status,
    /// The query and options of the last search: `Changed` with the same text doesn't search again.
    pub(in crate::ui::search) searched: Option<(String, SearchOptions)>,
    /// From the top of the scrollback to the bottom of the screen.
    pub(crate) matches: Vec<SearchMatch>,
    pub(crate) active: Option<usize>,
    /// The search after new output, waiting out its delay.
    pub(in crate::ui::search) refresh: Option<Task<()>>,
    /// How long the last search took: the delay of the next one after output follows it.
    pub(in crate::ui::search) last_duration: Duration,
    pub(in crate::ui::search) _query_subscription: Option<Subscription>,
}
