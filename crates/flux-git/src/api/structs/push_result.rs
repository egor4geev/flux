#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PushResult {
    /// What was pushed: "main → origin/main"; "Everything up-to-date" when there was nothing to push.
    pub summary: String,
    /// The branch had nothing to push.
    pub up_to_date: bool,
    /// How many tags are new on the remote.
    pub tags: usize,
}
