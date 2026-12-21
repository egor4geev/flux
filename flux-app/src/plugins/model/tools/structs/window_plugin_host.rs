use gpui::WeakEntity;

use crate::plugins::PluginStore;

/// Implements [`AgentPluginHost`](crate::agents::api::AgentPluginHost) over an optional window
/// [`PluginStore`] (also routing API ≥ 0.8 service tools when no window store is bound).
pub(in crate::plugins::model::tools) struct WindowPluginHost {
    pub(in crate::plugins::model::tools) store: Option<WeakEntity<PluginStore>>,
}
