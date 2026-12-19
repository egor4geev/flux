use crate::QuestionOption;

/// One question in an interactive prompt (`AskUserQuestion` or ACP `elicitation/create`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Question {
    pub question: String,
    /// Short chip label (optional; may be empty for ACP forms).
    pub header: String,
    pub options: Vec<QuestionOption>,
    pub multi_select: bool,
}
