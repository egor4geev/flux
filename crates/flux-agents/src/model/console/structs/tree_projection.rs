use crate::model::console::ProjectedRow;

/// Projected console rows and section counts built from [`AgentStore`](crate::AgentStore).
#[derive(Clone)]
pub(crate) struct TreeProjection {
    pub(crate) rows: Vec<ProjectedRow>,
    pub(crate) has_any_folders: bool,
    pub(crate) total_active_count: usize,
    pub(crate) root_now_count: usize,
    pub(crate) root_recent_count: usize,
    pub(crate) root_week_count: usize,
    pub(crate) all_count: Option<usize>,
}
