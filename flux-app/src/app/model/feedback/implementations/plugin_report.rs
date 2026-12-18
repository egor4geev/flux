use crate::app::model::feedback::PluginReport;

impl PluginReport {
    /// Whether the plugin has somewhere to report to: built in, or with a repository.
    pub fn reportable(&self) -> bool {
        self.bundled || self.repository.is_some()
    }
}
