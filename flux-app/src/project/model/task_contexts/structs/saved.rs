use crate::project::api::Tabs;

/// A saved context of a project.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::project::model::task_contexts) struct Saved {
    /// `user:<title>`, `plugin:<plugin>:<the plugin's key>`.
    pub(in crate::project::model::task_contexts) key: String,
    /// The plugin that keeps it; none — the user's.
    pub(in crate::project::model::task_contexts) plugin: Option<String>,
    pub(in crate::project::model::task_contexts) title: String,
    /// Seconds since 1970.
    pub(in crate::project::model::task_contexts) saved_at: u64,
    pub(in crate::project::model::task_contexts) tabs: Tabs,
}
