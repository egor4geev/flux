use std::collections::VecDeque;
use std::time::Instant;

use crate::model::enums::request_state::RequestState;
use crate::model::structs::board_request::BoardRequest;

/// Network requests of one mounted page: one at a time, in order, within the limits. The limits live
/// here because the page can bypass its own scripts. The time comes from the caller.
#[derive(Default)]
pub struct RequestQueue {
    pub(in crate::model) waiting: VecDeque<BoardRequest>,
    pub(in crate::model) current: Option<(u64, RequestState)>,
    pub(in crate::model) questions: u32,
    /// Starts of the last requests that ran without a question.
    pub(in crate::model) started: VecDeque<Instant>,
}
