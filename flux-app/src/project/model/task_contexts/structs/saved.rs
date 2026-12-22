use crate::project::api::Tabs;

/// A saved context of a project.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::project) struct Saved {
    /// `user:<title>`, `plugin:<plugin>:<the plugin's key>`.
    pub(in crate::project) key: String,
    /// The plugin that keeps it; none — the user's.
    pub(in crate::project) plugin: Option<String>,
    pub(in crate::project) title: String,
    /// Seconds since 1970.
    pub(in crate::project) saved_at: u64,
    pub(in crate::project) tabs: Tabs,
}
