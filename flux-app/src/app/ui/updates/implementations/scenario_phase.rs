use crate::app::model::updates::preview_phase;
use crate::app::services::updates::scenario_feed;
use crate::app::ui::updates::Updates;
use flux_update::Version;

/// `FLUX_SCENARIO_UPDATE=downloading:0.42` (or `preparing`, `ready`) with `FLUX_UPDATE_FEED`: the
/// status bar shows that phase of the feed's version from the start — a scenario can't hold a real
/// download still for a screenshot.
#[cfg(feature = "scenario")]
pub(in crate::app::ui::updates) fn scenario_phase(updates: &mut Updates) {
    let Some((phase, manifest)) = scenario_feed() else {
        return;
    };
    let version = manifest
        .map(|manifest| {
            updates.release = Some(manifest.clone());
            manifest.version
        })
        .unwrap_or_else(|| Version::new(0, 2, 0));
    updates.phase = preview_phase(phase, version);
}
