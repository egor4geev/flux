use std::rc::Rc;

use gpui::{App, Entity, SharedString, WeakEntity};

use crate::agents::api::{AgentPluginHost, PluginSessionAction, SessionToolHost};
use crate::plugins::model::tools::{SessionTools, WindowPluginHost};
use crate::plugins::{PluginStatus, PluginStore};

/// Creates an [`AgentPluginHost`] backed by `store` (or service-only tools when `store` is `None`).
pub(crate) fn plugin_host(store: Option<WeakEntity<PluginStore>>) -> Rc<dyn AgentPluginHost> {
    Rc::new(WindowPluginHost { store })
}

/// Creates an [`AgentPluginHost`] bound to `store`.
pub(crate) fn window_host(store: &Entity<PluginStore>) -> Rc<dyn AgentPluginHost> {
    plugin_host(Some(store.downgrade()))
}

impl AgentPluginHost for WindowPluginHost {
    fn create_session_tools(&self) -> Box<dyn SessionToolHost> {
        Box::new(SessionTools::new(self.store.clone()))
    }

    fn window_id(&self, cx: &App) -> Option<u64> {
        self.store
            .as_ref()
            .and_then(WeakEntity::upgrade)
            .map(|plugins| plugins.read(cx).window_id())
    }

    fn console_actions(&self, cx: &App) -> Vec<PluginSessionAction> {
        let Some(plugins) = self.store.as_ref().and_then(WeakEntity::upgrade) else {
            return Vec::new();
        };
        let plugins = plugins.read(cx);
        let mut actions = Vec::new();
        for plugin in plugins.plugins() {
            if !matches!(
                plugin.status,
                PluginStatus::Running | PluginStatus::Starting
            ) {
                continue;
            }
            for action in &plugin.entry.manifest.claude_actions {
                actions.push(PluginSessionAction {
                    title: SharedString::from(crate::agents::actions::substitute_agent(
                        plugin.tr(&action.title),
                        cx,
                    )),
                    plugin: plugin.id().to_string(),
                    action: action.id.clone(),
                });
            }
        }
        actions
    }
}
