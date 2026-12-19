#[cfg(feature = "scenario")]
use crate::plugins::services::conversation::view::scenario_file_action;
use gpui::App;
use std::path::Path;

/// The system's app opens a file — in a scenario with `FLUX_SCENARIO_OPEN_URL`, a line in that
/// file instead.
pub(crate) fn open_with_system(path: &Path, cx: &mut App) {
    #[cfg(feature = "scenario")]
    if scenario_file_action(path, "open") {
        return;
    }
    cx.open_with_system(path);
}

/// Finder (Explorer) with the file selected — in a scenario a line in `FLUX_SCENARIO_OPEN_URL`.
pub(crate) fn reveal_path(path: &Path, cx: &mut App) {
    #[cfg(feature = "scenario")]
    if scenario_file_action(path, "reveal") {
        return;
    }
    cx.reveal_path(path);
}
