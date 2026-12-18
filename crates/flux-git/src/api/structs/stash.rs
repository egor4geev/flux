#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stash {
    /// Its place in the list now: `stash@{index}`.
    pub index: usize,
    pub oid: String,
    /// The user's message ("Parser experiment"), or git's ("WIP on main: 4d7de13 Fix the parser").
    pub message: String,
    /// The branch it was made on; `None` — a detached HEAD.
    pub branch: Option<String>,
    /// Seconds since the epoch.
    pub time: i64,
}
