//! Safety guards: event deduplication, anti-loop self-echo filtering, per-target cooldown and
//! streak limiting, stale-event cutoff, quiet hours, and declarative field predicates.

/// The enums, one per file.
mod enums {
    pub(super) mod guard_outcome;
    pub(super) mod guard_reject;
}
/// The structs, one per file.
mod structs {
    pub(super) mod dedup_store;
    pub(super) mod guard_tracker;
    pub(super) mod target_guard_state;
}
/// The code: the methods of the types above (named as their files), the guard check of an event
/// and the evaluation of conditions.
mod implementations {
    pub(super) mod condition_evaluation;
    pub(super) mod dedup_store;
    pub(super) mod guard_evaluation;
    mod guard_reject;
    mod guard_tracker;
}

pub use enums::guard_outcome::GuardOutcome;
pub use enums::guard_reject::GuardReject;
pub use implementations::condition_evaluation::evaluate_condition;
pub use implementations::dedup_store::{DEDUP_RETENTION_SECS, MAX_DEDUP_ENTRIES};
pub use implementations::guard_evaluation::{
    evaluate_guard, is_stale_on_arrival, resolve_context_key,
};
pub use structs::dedup_store::DedupStore;
pub use structs::guard_tracker::GuardTracker;
pub use structs::target_guard_state::TargetGuardState;
