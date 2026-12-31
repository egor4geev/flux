//! Flux's tools that debug the project, for the agents of the window: they drive the debugger the
//! user has, in their sight, and wait while the user drives it. The calls themselves are in
//! `run_tools`; what they answer is written in `debug/model/for_agents`.

mod enums {
    pub(super) mod control;
    pub(super) mod motion;
}

mod structs {
    pub(super) mod standing;
}

mod implementations {
    pub(super) mod breakpoints;
    pub(super) mod driving;
    pub(super) mod evaluating;
    pub(super) mod motion;
    pub(super) mod reading;
    pub(super) mod values;
    pub(super) mod words;
}

use enums::control::Control;
use enums::motion::Motion;
use implementations::driving::{control, read_session};
pub(super) use implementations::driving::{next_stop, wait_for_own_control};
pub(super) use implementations::reading::answer;
use implementations::words::{GONE, MOVED, NOT_AN_EXPRESSION, TAKEN};
use structs::standing::Standing;

pub(super) use super::run_tools::call;
