use flux_agent::session::TurnSummary;
use gpui::Hsla;

use crate::model::transcript::stopped;
use flux_base::icons::IconName;
use flux_base::theme::UiColors;

/// The icon of a turn's end: done, stopped or failed.
pub(in crate::ui::transcript) fn turn_mark(
    summary: &TurnSummary,
    ui: UiColors,
) -> (IconName, Hsla) {
    if !summary.is_error {
        (IconName::CheckCircle, ui.success)
    } else if stopped(summary) {
        (IconName::Stop, ui.dim)
    } else {
        (IconName::Warning, ui.warning)
    }
}
