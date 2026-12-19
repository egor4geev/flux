use std::sync::atomic::{AtomicU64, Ordering};

use flux_plugin::api::events::Event;
use gpui::App;

use crate::plugins::model::tools::{Calls, Route, RouteTarget};
use crate::plugins::plugin_services;

// --- The app's calls ---

/// The next call's id: unique in the app, so in every instance.
pub(in crate::plugins::model::tools) fn next_id() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

pub(in crate::plugins::model::tools) fn send_target(
    target: &RouteTarget,
    plugin: &str,
    event: Event,
    cx: &App,
) {
    match target {
        RouteTarget::Window { store } => {
            if let Some(store) = store.upgrade() {
                store.read(cx).send_to(plugin, event);
            }
        }
        RouteTarget::Service => {
            let _ = plugin_services::send_to(plugin, event, cx);
        }
    }
}

pub(in crate::plugins::model::tools) fn route_target(id: u64, cx: &App) -> Option<RouteTarget> {
    cx.try_global::<Calls>()?
        .0
        .get(&id)
        .map(|route| route.target.clone())
}

pub(in crate::plugins::model::tools) fn forget_route(id: u64, cx: &mut App) -> Option<Route> {
    flux_plugin::automation::clear_call_grants(id);
    if cx.has_global::<Calls>() {
        cx.global_mut::<Calls>().0.remove(&id)
    } else {
        None
    }
}
