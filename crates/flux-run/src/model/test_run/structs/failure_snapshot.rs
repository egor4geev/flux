/// Redacted context for the agent, at most 8 KiB in UTF-8.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FailureSnapshot {
    pub text: String,
    pub bytes: usize,
}
