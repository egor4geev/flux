/// Parsed result of `session/prompt`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PromptResult {
    pub stop_reason: String,
    pub has_usage: bool,
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub thought_tokens: u64,
    pub total_tokens: u64,
}
