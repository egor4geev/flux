use std::collections::VecDeque;
use std::sync::Mutex;
use std::time::Instant;

use crate::model::output::Line;

/// A server's log; shared between the client's threads and the window.
pub struct ServerLog {
    pub(in crate::model::output) started: Instant,
    pub(in crate::model::output) lines: Mutex<VecDeque<Line>>,
}
