use gpui::WeakEntity;

use crate::PluginStore;

#[derive(Clone)]
pub(in crate::model::tools) enum RouteTarget {
    Window { store: WeakEntity<PluginStore> },
    Service,
}
