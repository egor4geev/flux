use std::path::PathBuf;

/// A proposed change to one file, as rendered by diff cards and diff tabs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditProposal {
    pub path: PathBuf,
    /// File text before the edit; `None` if the file does not exist yet.
    pub original: Option<String>,
    /// File text after the edit, or an error if the replacement cannot be applied cleanly.
    pub proposed: Result<String, String>,
}
