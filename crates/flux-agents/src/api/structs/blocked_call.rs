use crate::api::TaintSource;

/// A call refused because of what its chat has read: the chat says so and offers a clean one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BlockedCall {
    pub tool: String,
    /// The command or the expression that didn't run.
    pub code: String,
    pub source: TaintSource,
}
