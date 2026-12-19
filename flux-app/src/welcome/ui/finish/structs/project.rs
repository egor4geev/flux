use std::path::PathBuf;

/// A project the slide offers.
#[derive(Debug, Clone, PartialEq)]
pub struct Project {
    pub path: PathBuf,
    /// The git branch it is on, as the start screen shows it.
    pub branch: Option<String>,
}
