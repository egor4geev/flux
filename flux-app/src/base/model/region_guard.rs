//! Per-agent, per-route country check (ADR-041, ADR-044).
//!
//! Flux checks the public IP country for each distinct outbound network route ([`RouteKey`](flux_agent::region::RouteKey)) used
//! by registered agents: agents sharing a route (e.g. system proxy or direct) share a single
//! network check, while an agent configured with its own proxy checks its own route independently.
//!
//! Each agent judges the route's country against its own blocked-country list (`RU` by default).
//! When an agent becomes blocked, only *that* agent's sessions, one-shot `ask` runs, and terminal
//! processes (`claude`, `agy`, …) are stopped; other agents on allowed routes keep running.
//!
//! When it checks: at startup; every 10 s while any session on that route works, every minute
//! otherwise; immediately when network interfaces change (polled every 2 s); before a new request
//! when the last allowing answer is older than 10 s ([`FRESH`](crate::base::model::region_guard::implementations::region_guard::FRESH)); on "Check Again". A failed check
//! is retried once after 2 s before blocking.

/// The enums, one per file.
mod enums {
    pub(super) mod route_outcome;
    pub(super) mod verdict;
}
/// The structs, one per file.
mod structs {
    pub(super) mod agent_guard_state;
    pub(super) mod agent_rules;
    pub(super) mod check;
    pub(super) mod failure;
    pub(super) mod global_guard;
    pub(super) mod refusal;
    pub(super) mod region_guard;
    pub(super) mod route_state;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod agent_guard_state;
    pub(super) mod agent_processes;
    pub(super) mod country_names;
    pub(super) mod gates;
    pub(super) mod global_guard;
    pub(super) mod guard_setup;
    pub(super) mod network_fingerprint;
    pub(super) mod refusal;
    pub(super) mod region_guard;
    pub(super) mod route_state;
    pub(super) mod verdict;
    pub(super) mod verdicts;
}

pub use enums::verdict::Verdict;
pub use implementations::country_names::country_label;
pub use implementations::country_names::country_name;
pub use implementations::country_names::flag;
pub use implementations::gates::gate_for;
pub use implementations::gates::note_working_for;
pub use implementations::gates::notification_for;
pub use implementations::gates::stop_flag_for;
pub use implementations::gates::wait_for;
pub use implementations::gates::when_allowed_for;
pub use implementations::guard_setup::CheckCountry;
pub use implementations::guard_setup::check_again;
pub use implementations::guard_setup::global;
pub use implementations::guard_setup::init;
#[cfg(feature = "scenario")]
pub use implementations::guard_setup::simulate;
pub use implementations::verdicts::verdict;
pub use implementations::verdicts::verdict_for;
pub use structs::check::Check;
pub use structs::failure::Failure;
pub use structs::refusal::Refusal;
pub use structs::region_guard::RegionGuard;

use enums::route_outcome::RouteOutcome;
use implementations::agent_guard_state::Waiter;
use implementations::agent_processes::stop_agent_processes;
use implementations::guard_setup::{OVERRIDE, pretend};
use implementations::network_fingerprint::network_fingerprint;
use implementations::verdicts::{default_agent_id, judge_outcome};
use structs::agent_guard_state::AgentGuardState;
use structs::agent_rules::AgentRules;
use structs::global_guard::GlobalGuard;
use structs::route_state::RouteState;

pub(crate) use crate::base::api::{Gate, RegionEvent};
