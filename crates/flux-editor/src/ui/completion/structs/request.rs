use flux_lsp::lsp_types::CompletionResponse;
use gpui::Task;

use crate::model::completion::Origin;

pub(in crate::ui::completion) struct Request {
    pub(in crate::ui::completion) origin: Origin,
    /// Which request this is (the session's count): answers of a replaced one are dropped.
    pub(in crate::ui::completion) round: u64,
    /// The answers so far, by source; one that failed has none.
    pub(in crate::ui::completion) answers: Vec<(usize, CompletionResponse)>,
    pub(in crate::ui::completion) _task: Task<()>,
}
