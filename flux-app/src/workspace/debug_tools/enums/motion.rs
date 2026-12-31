use std::path::PathBuf;

use flux_dap::Step;

/// What `debug_continue_or_step` is asked for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::workspace::debug_tools) enum Motion {
    Continue,
    Step(Step),
    /// To this line, counted from 0.
    RunTo(PathBuf, usize),
    Pause,
    /// Nothing is done: only the next stop is waited for.
    Wait,
}
