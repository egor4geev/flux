use std::time::Duration;

#[derive(Debug, Clone, PartialEq)]
pub struct TurnSummary {
    pub duration: Duration,
    pub cost_usd: f64,
    pub is_error: bool,
    pub reason: Option<String>,
    pub errors: Vec<String>,
    /// Count of new LSP diagnostic errors introduced during this turn, when checked.
    pub new_lsp_errors: Option<usize>,
}
