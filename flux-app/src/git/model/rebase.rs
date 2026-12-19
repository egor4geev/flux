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

pub(in crate::git) use enums::rewrite::Rewrite;
pub(in crate::git) use implementations::rebase_plan::{
    drop_plan, meld_plan, melds, move_row_to, move_rows, plan_of, problem, run_of, set_action,
    short,
};
pub(in crate::git) use structs::ended::Ended;
pub(in crate::git) use structs::loaded::Loaded;
pub(in crate::git) use structs::meld_plan::MeldPlan;
pub(in crate::git) use structs::row::Row;
