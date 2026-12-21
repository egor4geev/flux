use std::sync::Arc;

/// A plugin's commit message template (API 0.3): an active task's "TRACK-142 Fix the sign-in".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommitTemplate {
    pub plugin: Arc<str>,
    /// Fills an empty message in the commit window.
    pub text: String,
    /// A message generated with Claude starts with it ("TRACK-142").
    pub prefix: Option<String>,
}
