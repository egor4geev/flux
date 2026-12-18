use gpui::WeakEntity;

use crate::plugins::PluginStore;

#[derive(Clone)]
pub(in crate::plugins::model::tools) enum RouteTarget {
    Window { store: WeakEntity<PluginStore> },
    Service,
}
