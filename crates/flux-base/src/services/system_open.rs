//! Opening files in the system's app and revealing them in Finder or Explorer, with scenario
//! recording when `FLUX_SCENARIO_OPEN_URL` is set.

use std::path::Path;

use gpui::App;

#[cfg(feature = "scenario")]
fn record_scenario_file_action(path: &Path, action: &str) -> bool {
    if let Some(file) = std::env::var_os("FLUX_SCENARIO_OPEN_URL") {
        use std::io::Write as _;
        if let Ok(mut file) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(file)
        {
            let _ = writeln!(file, "{action} {}", path.display());
        }
        return true;
    }
    false
}

/// The system's app opens a file — in a scenario with `FLUX_SCENARIO_OPEN_URL`, a line in that
/// file instead.
pub fn open_with_system(path: &Path, cx: &mut App) {
    #[cfg(feature = "scenario")]
    if record_scenario_file_action(path, "open") {
        return;
    }
    cx.open_with_system(path);
}

/// Finder (Explorer) with the file selected — in a scenario a line in `FLUX_SCENARIO_OPEN_URL`.
pub fn reveal_path(path: &Path, cx: &mut App) {
    #[cfg(feature = "scenario")]
    if record_scenario_file_action(path, "reveal") {
        return;
    }
    cx.reveal_path(path);
}
