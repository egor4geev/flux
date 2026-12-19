//! What rolling a turn back would do.

/// What rolling a turn back would do.
#[derive(Debug, Clone, PartialEq)]
pub struct RollbackCheck {
    /// The files that go back to what they were before the turn.
    pub files: Vec<String>,
    /// Of them, the ones changed on disk since Claude's last edit (by the user, by a later turn):
    /// that goes too.
    pub changed_since: Vec<String>,
    /// The files the turn created: they go to the Trash.
    pub created: Vec<String>,
}
