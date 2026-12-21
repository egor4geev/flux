use gpui::Entity;

use crate::services::plugin_services::PluginServices;

pub(in crate::services::plugin_services) struct GlobalServices(
    pub(in crate::services::plugin_services) Entity<PluginServices>,
);
