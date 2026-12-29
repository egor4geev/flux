/// Why closing a specific board tab asks for inline confirmation before removing it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CloseConfirmReason {
    PendingQuestion,
    PendingNetwork,
    StagedNotes,
}
