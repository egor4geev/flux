#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommitContent {
    /// As it is in the working tree; a file that is gone from the working tree is deleted.
    WorkTree,
    /// This content instead: only the checked changes of the file.
    Partial(Vec<u8>),
}
