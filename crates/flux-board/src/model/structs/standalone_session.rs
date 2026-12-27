use crate::api::gallery::SavedBoardSummary;
use crate::api::standalone::{StandalonePageBounds, StandaloneRefreshStatus};

/// Pure non-gpui state of a standalone full-screen board session: active board, neighbors from
/// the gallery's filtered order, refresh lifecycle, and deduplicated host stage bounds.
#[derive(Clone, Debug)]
pub struct StandaloneSession {
    pub(crate) neighbors: Vec<SavedBoardSummary>,
    pub(crate) index: usize,
    pub(crate) refresh: StandaloneRefreshStatus,
    pub(crate) page_ready: bool,
    pub(crate) last_bounds: Option<StandalonePageBounds>,
}
