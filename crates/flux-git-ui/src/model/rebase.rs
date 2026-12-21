//! The rebase dialog's logic without a window: its rows and the plan they make (oldest first), what
//! stops a plan, the runs of commits that meld and their joined messages, moving rows, the plans of
//! Fixup… / Squash Into… and Drop Commits, what a rewrite is and how it ended.

/// The enums, one per file.
mod enums {
    pub(super) mod rewrite;
}
/// The structs, one per file.
mod structs {
    pub(super) mod ended;
    pub(super) mod loaded;
    pub(super) mod meld_plan;
    pub(super) mod row;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod rebase_plan;
}

pub(crate) use enums::rewrite::Rewrite;
pub(crate) use implementations::rebase_plan::{
    drop_plan, meld_plan, melds, move_row_to, move_rows, plan_of, problem, run_of, set_action,
    short,
};
pub(crate) use structs::ended::Ended;
pub use structs::loaded::Loaded;
pub(crate) use structs::meld_plan::MeldPlan;
pub(crate) use structs::row::Row;
