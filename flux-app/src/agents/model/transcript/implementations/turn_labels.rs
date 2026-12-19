use flux_agent::session::TurnSummary;

use crate::agents::model::transcript::format_duration;
use crate::i18n::{tr, trf};

/// The user stopped the turn (Esc): not an error to point at.
pub(in crate::agents) fn stopped(summary: &TurnSummary) -> bool {
    matches!(
        summary.reason.as_deref(),
        Some("aborted_streaming" | "aborted_tools")
    )
}

/// How long a turn took, and why it ended when it didn't end well.
pub(in crate::agents) fn turn_label(summary: &TurnSummary) -> String {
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

/// What a turn would have cost at the API's prices (a tooltip).
pub(in crate::agents) fn turn_cost(summary: &TurnSummary) -> Option<String> {
    (summary.cost_usd > 0.).then(|| {
        trf(
            "≈ ${0} at API prices (with a subscription, it counts towards its limits)",
            &[&format!("{:.2}", summary.cost_usd)],
        )
    })
}

#[test]
fn stopped_turns_have_a_reason_and_no_zero_cost_tooltip() {
    let summary = TurnSummary {
        duration: std::time::Duration::from_secs(2),
        cost_usd: 0.,
        is_error: true,
        reason: Some("aborted_streaming".into()),
        errors: Vec::new(),
        new_lsp_errors: None,
    };
    assert!(stopped(&summary));
    assert!(turn_label(&summary).ends_with(tr("stopped")));
    assert_eq!(turn_cost(&summary), None);
}
