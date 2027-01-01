use super::super::ConsoleLine;
use std::collections::VecDeque;
/// A bounded transcript whose line numbers survive eviction.
#[derive(Default, Debug)]
pub struct Console {
    pub(in crate::model::state) lines: VecDeque<ConsoleLine>,
    /// Bytes of plain text gone from the beginning, evicted or cleared.
    pub(in crate::model::state) gone: usize,
    pub(in crate::model::state) bytes: usize,
    pub(in crate::model::state) next: u64,
    pub(in crate::model::state) partial: bool,
    pub(in crate::model::state) dropped: bool,
}
