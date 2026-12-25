#[cfg(feature = "scenario")]
use std::time::SystemTime;

use flux_flow::{NodeKind, RunStatus};
use gpui::App;

use crate::model::catalog::plugin_display_name;
use flux_base::i18n::{Lang, lang, tr, trf};

// --- Shared localization, condition, parameter, and formatting helpers ---

pub(crate) fn plugin_short_name(plugin_id: &str, cx: &App) -> String {
    plugin_display_name(plugin_id, cx)
}

pub(crate) fn trigger_label(trigger_id: &str) -> &'static str {
    match trigger_id {
        "mention" => tr("Mention"),
        "direct-message" => tr("Direct message"),
        "new-message" => tr("Any message"),
        "summoned" => tr("Summoned"),
        "assigned" => tr("Assigned to me"),
        "board-update" => tr("Board updated"),
        "interval" => tr("Interval"),
        "cron" => tr("Cron"),
        _ => tr("Trigger"),
    }
}

pub(crate) fn port_label(port_id: &str) -> String {
    match port_id {
        "out" => tr("event").to_string(),
        "pass" => tr("pass").to_string(),
        "skip" => tr("skip").to_string(),
        "ok" => tr("quota ok").to_string(),
        "fail" => tr("failed").to_string(),
        "pause" => tr("paused").to_string(),
        "done" => tr("finished").to_string(),
        "approved" => tr("approved").to_string(),
        "rejected" => tr("rejected").to_string(),
        "code" => tr("code").to_string(),
        "chat" => tr("chat").to_string(),
        "reply" => tr("reply").to_string(),
        "ignore" => tr("ignore").to_string(),
        "answer" => tr("answer").to_string(),
        "fix" => tr("fix").to_string(),
        other if !other.trim().is_empty() => other.to_string(),
        _ => tr("next").to_string(),
    }
}

/// Node-aware port label: `"ok"` reads as "quota ok" on `QuotaRouter` and "finished" on `FluxOp`.
pub(crate) fn port_label_for_node(kind: &NodeKind, port_id: &str) -> String {
    if port_id == "ok" && !matches!(kind, NodeKind::QuotaRouter(_)) {
        return tr("finished").to_string();
    }
    port_label(port_id)
}

pub(crate) fn run_status_label(status: &RunStatus) -> &'static str {
    match status {
        RunStatus::Running => tr("Running"),
        RunStatus::WaitingApproval => tr("Waiting approval"),
        RunStatus::Paused => tr("Paused"),
        RunStatus::Completed => tr("Completed"),
        RunStatus::Skipped => tr("Skipped"),
        RunStatus::Rejected => tr("Rejected"),
        RunStatus::Cancelled => tr("Cancelled"),
        RunStatus::Failed => tr("Failed"),
    }
}

pub(crate) fn format_duration_ms(ms: u64) -> String {
    if ms < 1000 {
        trf("{0} ms", &[&ms.to_string()])
    } else if ms < 60_000 {
        let secs = ms as f64 / 1000.0;
        let secs = match lang() {
            Lang::En => format!("{secs:.1}"),
            Lang::Ru => format!("{secs:.1}").replace('.', ","),
        };
        trf("{0} s", &[&secs])
    } else {
        let mins = ms / 60_000;
        let rem_secs = (ms % 60_000) / 1000;
        trf("{0} m {1} s", &[&mins.to_string(), &rem_secs.to_string()])
    }
}

/// Helper for scenario tests to build a live synthetic trigger event timestamped `now`.
#[cfg(feature = "scenario")]
pub fn now_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

#[cfg(test)]
mod tests {
    use super::*;
    use flux_flow::FluxOpConfig;

    #[test]
    fn port_label_preserves_custom_router_branch_names() {
        assert_eq!(port_label("urgent"), "urgent");
        assert_eq!(port_label("escalate_l2"), "escalate_l2");
    }

    #[test]
    fn port_label_for_node_distinguishes_quota_ok_from_flux_op_ok() {
        let quota = NodeKind::QuotaRouter(flux_flow::QuotaRouterConfig {
            agents: Vec::new(),
            work_kind: flux_flow::WorkKind::Chat,
            requires_worktree: false,
            keep_awake: false,
            pause_policy: None,
            ok_port: "ok".into(),
            routes: Vec::new(),
        });
        let notify = NodeKind::FluxOp(FluxOpConfig::Notify {
            title_template: String::new(),
            body_template: String::new(),
            also_remote: true,
        });
        assert_eq!(port_label_for_node(&quota, "ok"), tr("quota ok"));
        assert_eq!(port_label_for_node(&notify, "ok"), tr("finished"));
    }
}
