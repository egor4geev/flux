use flux_agent::session::TurnSummary;
use gpui::Hsla;

use crate::agents::ui::transcript::format_duration;
use crate::base::icons::IconName;
use crate::base::theme::UiColors;
use crate::i18n::{tr, trf};

/// The user stopped the turn (Esc): not an error to point at.
pub(in crate::agents::ui::transcript) fn stopped(summary: &TurnSummary) -> bool {
    matches!(
        summary.reason.as_deref(),
        Some("aborted_streaming" | "aborted_tools")
    )
}

/// How long a turn took, and why it ended when it didn't end well.
pub(in crate::agents::ui::transcript) fn turn_label(summary: &TurnSummary) -> String {
    let mut label = format_duration(summary.duration);
    if summary.is_error {
        let reason = match summary.reason.as_deref() {
            Some("aborted_streaming" | "aborted_tools") => tr("stopped"),
            Some("max_turns") => tr("the turn limit was reached"),
            Some("prompt_too_long") => tr("the conversation is too long, /compact it"),
            Some("budget_exhausted") => tr("the budget is spent"),
            _ => tr("ended with an error"),
        };
        label = format!("{label} · {reason}");
    }
    label
}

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

/// What a turn would have cost at the API's prices (a tooltip).
pub(in crate::agents::ui::transcript) fn turn_cost(summary: &TurnSummary) -> Option<String> {
    (summary.cost_usd > 0.).then(|| {
        trf(
            "≈ ${0} at API prices (with a subscription, it counts towards its limits)",
            &[&format!("{:.2}", summary.cost_usd)],
        )
    })
}
