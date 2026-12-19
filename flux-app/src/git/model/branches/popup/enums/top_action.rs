/// An action at the top of the popup.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TopAction {
    UpdateProject,
    Commit,
    Push,
    NewBranch,
    CheckoutRevision,
}
