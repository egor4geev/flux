use crate::services::status::BranchState;

impl BranchState {
    /// For the title bar: the branch, or the short hash of a detached HEAD.
    pub fn label(&self) -> Option<String> {
        match (&self.head, &self.oid) {
            (Some(head), _) => Some(head.clone()),
            (None, Some(oid)) => Some(oid.chars().take(7).collect()),
            (None, None) => None,
        }
    }
}
