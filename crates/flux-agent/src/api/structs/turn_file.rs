use std::path::PathBuf;

/// Summary of one file changed during a turn (rendered in the "Done" card).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TurnFile {
    pub path: PathBuf,
    pub added: usize,
    pub removed: usize,
    pub created: bool,
}
