/// What the Stash tab asks the commit window (and the workspace) to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StashPanelEvent {
    /// Esc: back to the editor.
    FocusEditor,
}
