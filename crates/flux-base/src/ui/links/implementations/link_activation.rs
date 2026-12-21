//! The current window's plugin hub and the browser action.

use gpui::{App, EntityId, Window};

use crate::ui::links::structs::window_store::WindowStore;
impl gpui::Global for WindowStore {}

pub fn init(resolve: fn(&Window, &App) -> Option<EntityId>, cx: &mut App) {
    cx.set_global(WindowStore(resolve));
}

/// The plugin hub of a window: its links are the ones the window shows.
pub fn store_of(window: &Window, cx: &App) -> Option<EntityId> {
    (cx.try_global::<WindowStore>()?.0)(window, cx)
}

/// Opens a web link of Markdown in the browser — in a scenario with `FLUX_SCENARIO_OPEN_URL`, a
/// line in that file instead (the author's browser stays alone).
pub fn open_url(url: &str, cx: &mut App) {
    #[cfg(feature = "scenario")]
    if crate::services::links::record_scenario_url(url) {
        return;
    }
    cx.open_url(url);
}
