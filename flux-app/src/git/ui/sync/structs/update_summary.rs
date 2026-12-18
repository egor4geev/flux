/// What Update Project did, put together for one notification.
#[derive(Debug, Default, PartialEq)]
pub(in crate::git::ui::sync) struct UpdateSummary {
    /// One line per repository that got something, or that has something to say.
    pub(in crate::git::ui::sync) lines: Vec<String>,
    pub(in crate::git::ui::sync) updated: bool,
    pub(in crate::git::ui::sync) conflicts: bool,
    /// Repositories without an upstream (and nothing else happened).
    pub(in crate::git::ui::sync) no_upstream: Vec<String>,
}
