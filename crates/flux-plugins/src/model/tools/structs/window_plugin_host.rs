use gpui::WeakEntity;

use crate::PluginStore;

/// Implements [`AgentPluginHost`](crate::agents::api::AgentPluginHost) over an optional window
/// [`PluginStore`] (also routing API ≥ 0.8 service tools when no window store is bound).
pub(in crate::model::tools) struct WindowPluginHost {
    pub(in crate::model::tools) store: Option<WeakEntity<PluginStore>>,
}
