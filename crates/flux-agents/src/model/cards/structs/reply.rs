use crate::model::cards::ReplyKind;

/// What the message field answers while the agent waits: the question of the card with the keys.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reply {
    /// The question's id in the session.
    pub id: String,
    pub kind: ReplyKind,
    /// The text of the question on screen; empty for a permission and a plan.
    pub question: String,
    /// The user chose to write ("Your answer…", "Change…"): the field says what it answers.
    pub asked: bool,
}
