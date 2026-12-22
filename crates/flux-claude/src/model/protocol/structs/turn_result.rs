/// `result`: the end of a turn.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TurnResult {
    /// "success", "error_during_execution", "error_max_turns"…
    pub subtype: String,
    pub is_error: bool,
    pub text: Option<String>,
    pub duration_ms: u64,
    pub num_turns: u32,
    /// For the whole process so far (it grows from turn to turn).
    pub total_cost_usd: f64,
    /// "completed", "aborted_streaming", "aborted_tools", "max_turns", "prompt_too_long"…
    pub terminal_reason: Option<String>,
    /// The context window of the main model, from `modelUsage`.
    pub context_window: Option<u64>,
    /// Input tokens of the turn's last call (cached ones included): how full the context is.
    pub context_tokens: Option<u64>,
    pub errors: Vec<String>,
    /// The local slash command this turn ran ("cost", "context").
    pub local_command: Option<String>,
}
