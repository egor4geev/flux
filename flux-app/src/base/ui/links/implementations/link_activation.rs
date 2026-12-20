//! The current window's plugin hub and the browser action.

use gpui::{App, EntityId, Window};

use crate::workspace::Workspace;

/// The plugin hub of a window: its links are the ones the window shows.
pub(crate) fn store_of(window: &Window, cx: &App) -> Option<EntityId> {
    let workspace = window.root::<Workspace>().flatten()?;
    Some(workspace.read(cx).plugins.entity_id())
}

/// Opens a web link of Markdown in the browser — in a scenario with `FLUX_SCENARIO_OPEN_URL`, a
/// line in that file instead (the author's browser stays alone).
pub(crate) fn open_url(url: &str, cx: &mut App) {
    #[cfg(feature = "scenario")]
    if crate::base::services::links::record_scenario_url(url) {
        return;
    }
    cx.open_url(url);
}
