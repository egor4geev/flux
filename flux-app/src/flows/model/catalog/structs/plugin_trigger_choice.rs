/// One trigger option declared by an installed plugin manifest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PluginTriggerChoice {
    pub id: String,
    pub title: String,
    pub description: String,
}
