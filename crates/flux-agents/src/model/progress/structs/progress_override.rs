use std::time::Instant;

use crate::model::progress::{ProgressAction, ProgressQuestion, ProgressStep, StripKind};

/// Explicit progress information supplied by an MCP tool (`show_progress`) or board (`ask_on_board`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProgressOverride {
    pub kind: Option<StripKind>,
    pub title: Option<String>,
    pub text: Option<String>,
    pub side: Option<String>,
    pub steps: Option<Vec<ProgressStep>>,
    pub question: Option<ProgressQuestion>,
    pub actions: Vec<ProgressAction>,
    pub updated_at: Option<Instant>,
}
