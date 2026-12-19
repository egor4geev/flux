/// What Update Project did, put together for one notification.
#[derive(Debug, Default, PartialEq)]
pub(in crate::git) struct UpdateSummary {
    /// One line per repository that got something, or that has something to say.
    pub(in crate::git::model::sync) lines: Vec<String>,
    pub(in crate::git::model::sync) updated: bool,
    pub(in crate::git) conflicts: bool,
    /// Repositories without an upstream (and nothing else happened).
    pub(in crate::git::model::sync) no_upstream: Vec<String>,
}
