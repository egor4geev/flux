use flux_flow::{Flow, RunLogEntry, RunStatus};

use crate::model::editor::run_status_label;
use crate::model::flow_list::{FlowStatus, StatusTone};
use crate::model::summary::past_time_label;
use flux_base::i18n::{tr, trn};

/// The line about `flow`: what needs the user first, then its last run.
pub(crate) fn flow_status(
    flow: &Flow,
    stopped: bool,
    issues: usize,
    approvals: usize,
    last_run: Option<&RunLogEntry>,
    now: u64,
) -> FlowStatus {
    let line = |text: String, tone| FlowStatus { text, tone };
    if stopped && flow.enabled {
        return line(tr("All stopped").to_string(), StatusTone::Waiting);
    }
    if issues > 0 {
        return line(trn(issues, "{n} issue", "{n} issues"), StatusTone::Waiting);
    }
    if approvals > 0 {
        return line(
            trn(approvals, "{n} awaiting approval", "{n} awaiting approval"),
            StatusTone::Waiting,
        );
    }
    let Some(run) = last_run else {
        return line(tr("Never run").to_string(), StatusTone::Quiet);
    };
    let tone = match run.status {
        RunStatus::Failed => StatusTone::Bad,
        RunStatus::Completed if flow.enabled => StatusTone::Good,
        RunStatus::WaitingApproval | RunStatus::Paused => StatusTone::Waiting,
        _ => StatusTone::Quiet,
    };
    line(
        format!(
            "{} · {}",
            run_status_label(&run.status),
            past_time_label(run.finished_at_unix, now)
        ),
        tone,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::templates::create_blank_flow;

    fn run(status: RunStatus) -> RunLogEntry {
        serde_json::from_value(serde_json::json!({
            "run_id": "r", "flow_id": "f", "event_id": "e", "started_at_unix": 1_000_000,
            "finished_at_unix": 1_000_000, "status": status, "path": [], "edges": [],
            "step_durations_ms": [], "summary": ""
        }))
        .unwrap()
    }

    #[test]
    fn what_needs_the_user_goes_before_the_last_run() {
        let mut flow = create_blank_flow(&[], None);
        flow.enabled = true;
        let failed = run(RunStatus::Failed);
        let now = 1_000_000;
        let status = |stopped, issues, approvals, last| {
            flow_status(&flow, stopped, issues, approvals, last, now)
        };
        assert_eq!(status(true, 2, 1, Some(&failed)).text, "All stopped");
        assert_eq!(status(false, 2, 1, Some(&failed)).text, "2 issues");
        assert_eq!(
            status(false, 0, 1, Some(&failed)).text,
            "1 awaiting approval"
        );
        assert_eq!(status(false, 0, 0, Some(&failed)).tone, StatusTone::Bad);
        assert_eq!(status(false, 0, 0, None).text, "Never run");
    }

    #[test]
    fn a_flow_that_is_off_is_not_green() {
        let mut flow = create_blank_flow(&[], None);
        let done = run(RunStatus::Completed);
        flow.enabled = false;
        assert_eq!(
            flow_status(&flow, true, 0, 0, Some(&done), 1_000_000).tone,
            StatusTone::Quiet
        );
        flow.enabled = true;
        assert_eq!(
            flow_status(&flow, false, 0, 0, Some(&done), 1_000_000).tone,
            StatusTone::Good
        );
    }
}
