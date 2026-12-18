//! Quota, region, and resource-budget routing (`QuotaRouter` — "Limits and country").
//!
//! Selection rule (ADR-045):
//! 1. System-level budgets are checked first: thermal throttling (`Serious+`), AC power for code
//!    work, free disk space for worktrees (`>= 20 GiB` by default), and active concurrency caps
//!    (max 2 flow runs, max 1 code run).
//! 2. Candidate agents are tried in the node's configured order: the first agent that is enabled,
//!    ready, allowed in the current country, and strictly above its 5h (and optional 7d) reserve
//!    wins. An already-running session never migrates to another agent.
//! 3. If no candidate is eligible, returns [`QuotaDecision::Pause`] with the most actionable
//!    [`PauseReason`] and earliest `resets_at_unix` (when waiting on quota).
//!
//! [`PauseReason`]: crate::PauseReason

/// The enums, one per file.
mod enums {
    pub(super) mod limit_check;
    pub(super) mod quota_decision;
}
/// The structs, one per file.
mod structs {
    pub(super) mod active_counts;
    pub(super) mod resource_budgets;
}
/// The code: the defaults of the budgets (named as their file), the system budget check, the agent
/// routing and the reserve check of an agent's limit windows.
mod implementations {
    pub(super) mod agent_routing;
    pub(super) mod reserve_check;
    pub(super) mod resource_budgets;
    pub(super) mod system_budgets;
}

use enums::limit_check::LimitCheck;
pub use enums::quota_decision::QuotaDecision;
pub use implementations::agent_routing::{evaluate_quota_router, select_candidate_agent};
use implementations::reserve_check::check_limits_against_reserve;
pub use implementations::reserve_check::window_above_reserve;
pub use implementations::resource_budgets::{
    DEFAULT_MAX_CONCURRENT_CODE_RUNS, DEFAULT_MAX_CONCURRENT_RUNS, DEFAULT_MIN_FREE_DISK_BYTES,
    DEFAULT_SESSION_IDLE_TIMEOUT_SECS,
};
pub use implementations::system_budgets::check_system_resources;
pub use structs::active_counts::ActiveCounts;
pub use structs::resource_budgets::ResourceBudgets;
