use flux_git::FileStatus;

/// A file as the commit would take it, for Claude's message.
pub(crate) struct MessageFile {
    pub relative: String,
    pub status: FileStatus,
    /// HEAD's text (empty for a new file).
    pub old: String,
    /// The committed text (empty for a deleted file).
    pub new: String,
}
