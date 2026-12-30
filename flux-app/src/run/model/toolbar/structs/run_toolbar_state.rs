use std::time::Instant;

use flux_run::{RunConfig, RunState};
use gpui::Task;

/// Per-window state of the title bar Run toolbar: the configurations, the chosen one, and the run
/// it shows. The runs themselves belong to the run panel.
#[derive(Default)]
pub(crate) struct RunToolbarState {
    pub(crate) configs: Vec<RunConfig>,
    pub(crate) selected_id: Option<String>,
    /// The tab of the run panel whose run is shown.
    pub(crate) shown_run: Option<u64>,
    /// The configuration of that run while it goes on, kept separate from `selected_id` so
    /// switching the choice or deleting configurations never misattributes a live timer or loses
    /// Stop.
    pub(crate) running_config: Option<RunConfig>,
    pub(crate) state: RunState,
    pub(crate) started_at: Option<Instant>,
    /// The configurations are being read.
    pub(crate) loading: Option<Task<()>>,
}
