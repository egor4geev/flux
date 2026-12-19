use serde_json::Value;

/// User's response to a [`Pending`](crate::session::Pending) request.
#[derive(Debug, Clone, PartialEq)]
pub enum Answer {
    Allow {
        remember: Vec<Value>,
    },
    Deny {
        message: String,
        interrupt: bool,
    },
    /// User's accepted version of an edit (only editable when
    /// `Capabilities::edit_diff_before_accept` is true).
    Edit {
        text: String,
        remember: Vec<Value>,
    },
    /// Answers to a `PendingKind::Questions` card: `(question_text, chosen_answer)`.
    Answers(Vec<(String, String)>),
    ApprovePlan {
        accept_edits: bool,
    },
    KeepPlanning(String),
    /// Direct selection of an explicit [`PermissionOption::option_id`](crate::session::PermissionOption::option_id) (ACP).
    ChooseOption {
        option_id: String,
    },
}
