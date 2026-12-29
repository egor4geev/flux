use std::time::Instant;

use flux_run::{RunConfig, RunSpec, RunState};
use gpui::{SharedString, Subscription, Task, WeakEntity};

use crate::terminal::{TerminalGroup, TerminalView};

/// Per-window state of the title bar Run toolbar and its active terminal execution.
#[derive(Default)]
pub(crate) struct RunToolbarState {
    pub(crate) configs: Vec<RunConfig>,
    pub(crate) selected_id: Option<String>,
    /// Snapshot of the target currently `Building` or `Running`, kept separate from `selected_id`
    /// so switching selection or deleting configs never misattributes a live timer or loses Stop.
    pub(crate) running_config: Option<RunConfig>,
    /// Target id that owns the current non-idle error status (`Exited` / `Failed`).
    pub(crate) status_config_id: Option<String>,
    pub(crate) state: RunState,
    pub(crate) started_at: Option<Instant>,
    pub(crate) active_terminal: Option<(WeakEntity<TerminalGroup>, WeakEntity<TerminalView>)>,
    pub(crate) pending_main: Option<(RunSpec, SharedString)>,
    pub(crate) terminal_subscription: Option<Subscription>,
    pub(crate) terminal_release_subscription: Option<Subscription>,
    pub(crate) timer_task: Option<Task<()>>,
    pub(crate) generation: u64,
}
