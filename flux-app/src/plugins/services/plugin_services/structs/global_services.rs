use gpui::Entity;

use crate::plugins::services::plugin_services::PluginServices;

pub(in crate::plugins::services::plugin_services) struct GlobalServices(
    pub(in crate::plugins::services::plugin_services) Entity<PluginServices>,
);
