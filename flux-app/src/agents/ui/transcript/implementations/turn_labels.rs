use flux_agent::session::TurnSummary;
use gpui::Hsla;

use crate::agents::model::transcript::stopped;
use crate::base::icons::IconName;
use crate::base::theme::UiColors;

/// The icon of a turn's end: done, stopped or failed.
pub(in crate::agents::ui::transcript) fn turn_mark(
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
