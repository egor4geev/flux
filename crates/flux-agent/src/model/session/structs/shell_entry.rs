use std::time::{Duration, Instant};

use crate::model::session::ShellState;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShellEntry {
    pub command: String,
    pub output: String,
    pub state: ShellState,
    pub exit_code: Option<i32>,
    pub duration: Option<Duration>,
    pub started: Option<Instant>,
    pub delivered: bool,
}
