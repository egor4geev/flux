//! Settings → Plugins: the plugin manager.

use gpui::prelude::*;
use gpui::{Context, Entity, Window};

use crate::frame::model::settings_view::Section;
use crate::frame::ui::settings_view::SettingsView;
use crate::plugins::manager::{PluginManager, PluginManagerEvent};

impl SettingsView {
    /// The Plugins page: made once, then kept with its search and selection.
    pub(super) fn manager(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<PluginManager> {
        if let Some(manager) = &self.manager {
            return manager.clone();
        }
        let plugins = self.plugins.clone();
        let manager = cx.new(|cx| PluginManager::new(plugins, window, cx));
        cx.subscribe_in(&manager, window, |this, _, event, window, cx| match event {
            PluginManagerEvent::OpenSettings(id) => {
                this.select(Section::Plugin(id.clone()), window, cx)
            }
        })
        .detach();
        self.manager = Some(manager.clone());
        manager
    }
}
