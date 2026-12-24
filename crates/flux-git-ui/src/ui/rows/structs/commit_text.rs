/// What a two-line row says of a commit, wherever it was read from.
pub(crate) struct CommitText<'a> {
    pub(crate) short: &'a str,
    pub(crate) summary: &'a str,
    pub(crate) author: &'a str,
    /// Unix seconds.
    pub(crate) time: i64,
}
