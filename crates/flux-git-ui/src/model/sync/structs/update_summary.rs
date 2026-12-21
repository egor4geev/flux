/// What Update Project did, put together for one notification.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct UpdateSummary {
    /// One line per repository that got something, or that has something to say.
    pub(in crate::model::sync) lines: Vec<String>,
    pub(in crate::model::sync) updated: bool,
    pub(crate) conflicts: bool,
    /// Repositories without an upstream (and nothing else happened).
    pub(in crate::model::sync) no_upstream: Vec<String>,
}
