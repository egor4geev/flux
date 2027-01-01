//! Flux's tools that run and test the project, for the agents of the window. The run panel does it,
//! in sight of the user; here are only the calls themselves: what they wait for, when they are
//! refused, what the user approves and what is answered. The words of a run are in
//! `run/model/for_agents`.
//!
//! A call never keeps the window: it holds only a weak reference to it, waits for changes of the
//! panel or of the debugger, and is let go when the agent withdraws it.

mod enums {
    pub(super) mod values;
    pub(super) mod watched;
}

mod structs {
    pub(super) mod call;
    pub(super) mod launch_plan;
    pub(super) mod occupant;
    pub(super) mod told_arguments;
    pub(super) mod watch;
}

mod implementations {
    pub(super) mod call;
    pub(super) mod describing;
    mod launch_plan;
    mod launching;
    mod listing;
    mod occupant;
    mod reading;
    mod targets;
    mod told_arguments;
    pub(super) mod variables;
    mod waiting;
}

use enums::values::Values;
pub(super) use enums::watched::Watched;
pub(super) use implementations::call::call;
use implementations::describing::{describe, facts, is_attach, runner_words};
use implementations::variables::variables_words;
pub(super) use structs::call::Call;
use structs::launch_plan::LaunchPlan;
use structs::occupant::Occupant;
use structs::told_arguments::ToldArguments;
use structs::watch::Watch;
