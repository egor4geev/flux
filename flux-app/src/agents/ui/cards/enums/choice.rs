use serde_json::Value;

// --- Rows ---

/// What a row of a card does.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::agents::ui::cards) enum Choice {
    /// Allow (accept an edit), remembering the chosen "don't ask again" suggestions.
    Allow {
        remember: Vec<Value>,
    },
    /// Deny: the field for what to do instead opens.
    Deny,
    Approve {
        accept_edits: bool,
    },
    /// Keep planning: the field for the feedback opens.
    KeepPlanning,
}
