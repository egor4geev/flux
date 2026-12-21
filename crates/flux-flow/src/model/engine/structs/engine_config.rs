use crate::quota::ResourceBudgets;

/// Configuration knobs for [`FlowEngine`].
///
/// [`FlowEngine`]: crate::FlowEngine
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EngineConfig {
    pub budgets: ResourceBudgets,
    pub max_queue_per_flow: usize,
    pub max_digest_entries: usize,
    pub max_io_history: usize,
}
