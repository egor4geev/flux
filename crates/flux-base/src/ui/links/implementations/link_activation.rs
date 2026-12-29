//! The current window's plugin hub, local file opener, and browser action.

use std::path::PathBuf;

use gpui::{App, EntityId, Window};

use crate::ui::links::structs::file_opener::FileOpener;
use crate::ui::links::structs::window_store::WindowStore;
impl gpui::Global for WindowStore {}
impl gpui::Global for FileOpener {}

pub fn init(resolve: fn(&Window, &App) -> Option<EntityId>, cx: &mut App) {
    cx.set_global(WindowStore(resolve));
}

pub fn init_file_opener(open: fn(PathBuf, Option<usize>, &mut Window, &mut App), cx: &mut App) {
    cx.set_global(FileOpener(open));
}

/// The plugin hub of a window: its links are the ones the window shows.
pub fn store_of(window: &Window, cx: &mut App) -> Option<EntityId> {
    (cx.try_global::<WindowStore>()?.0)(window, cx)
}

/// Opens a local `file://` Markdown link in Flux's editor (never via the OS URL handler).
pub fn open_file_link(path: PathBuf, line: Option<usize>, window: &mut Window, cx: &mut App) {
    if let Some(open) = cx.try_global::<FileOpener>().map(|opener| opener.0) {
        open(path, line, window, cx);
    }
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
