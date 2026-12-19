/// What the log shows: every filter narrows it down.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LogFilter {
    /// Where to start: branch names, tags, commits. Empty — every branch (local and remote), tag
    /// and HEAD, as JetBrains' "All" branches.
    pub revs: Vec<String>,
    /// Authors (any of them): a part of the name or e-mail, case-insensitive.
    pub authors: Vec<String>,
    /// Commits made (committer date) at or after this time, seconds since the epoch.
    pub since: Option<i64>,
    /// …and at or before this one.
    pub until: Option<i64>,
    /// Commits that touched these paths (relative to the working tree, `/`; a directory — anything
    /// in it).
    pub paths: Vec<String>,
    /// A part of the message (case-insensitive, not a pattern), or a hash prefix (4+ hex
    /// characters): commits whose hash starts with it are found too.
    pub text: Option<String>,
}
