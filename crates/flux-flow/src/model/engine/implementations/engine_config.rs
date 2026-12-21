use crate::model::engine::EngineConfig;
use crate::queue::{DEFAULT_MAX_DIGEST_ENTRIES, DEFAULT_MAX_QUEUE_PER_FLOW};
use crate::quota::ResourceBudgets;

/// Default number of recent runs whose full step I/O is kept in RAM for the Inspector "Data" tab.
pub const DEFAULT_MAX_IO_HISTORY: usize = 100;

impl Default for EngineConfig {
    fn default() -> Self {
        Self {
            budgets: ResourceBudgets::default(),
            max_queue_per_flow: DEFAULT_MAX_QUEUE_PER_FLOW,
            max_digest_entries: DEFAULT_MAX_DIGEST_ENTRIES,
            max_io_history: DEFAULT_MAX_IO_HISTORY,
        }
    }
}
