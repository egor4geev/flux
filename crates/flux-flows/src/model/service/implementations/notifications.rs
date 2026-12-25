use flux_flow::{
    DigestReason, EngineSnapshot, FlowNotification, NotificationKind as FlowNoticeKind, PauseReason,
};
use flux_plugin::automation::NoticeKind as PluginNoticeKind;

use crate::model::service::{NotificationSeverity, flow_name_of};
use flux_base::i18n::{tr, trf};

pub(crate) fn pause_reason_label(reason: &PauseReason) -> String {
    match reason {
        PauseReason::QuotaExhausted { .. } => tr("Quota reserve reached").to_string(),
        PauseReason::RegionBlocked { country: Some(c) } => trf("Blocked in {0}", &[&c.as_str()]),
        PauseReason::RegionBlocked { country: None } => tr("Blocked by country check").to_string(),
        PauseReason::RegionChecking => tr("Checking country…").to_string(),
        PauseReason::NoReadyAgent => tr("No ready agent").to_string(),
        PauseReason::OnBattery => tr("Waiting for power adapter").to_string(),
        PauseReason::ThermalThrottling => tr("Paused while Mac cools down").to_string(),
        PauseReason::LowDiskSpace { .. } => tr("Low disk space").to_string(),
        PauseReason::ConcurrencyLimit { .. } => {
            tr("Waiting for an active run to finish").to_string()
        }
        PauseReason::ContextBusy => tr("Another run is active for this target").to_string(),
        PauseReason::CooldownActive { .. } => tr("Cooldown active").to_string(),
        PauseReason::QuietHours { .. } => tr("Quiet hours").to_string(),
    }
}

pub(crate) fn digest_reason_label(reason: &DigestReason) -> &'static str {
    match reason {
        DigestReason::WhileFluxClosed => tr("While Flux was closed"),
        DigestReason::ExpiredWhilePaused => tr("Expired during pause"),
        DigestReason::QueueOverflow => tr("Queue overflow"),
        DigestReason::ApprovalExpired => tr("Approval expired"),
        DigestReason::InterruptedByCrash => tr("Interrupted before restart"),
    }
}

pub(in crate::model::service) fn localize_notification(
    n: &FlowNotification,
    snapshot: &EngineSnapshot,
) -> (String, String, NotificationSeverity) {
    let flow_name = n
        .flow_id
        .as_ref()
        .map(|id| flow_name_of(snapshot, id).to_string())
        .unwrap_or_default();
    match n.kind {
        FlowNoticeKind::ApprovalNeeded => (
            tr("Approval needed").to_string(),
            if flow_name.is_empty() {
                n.body.clone()
            } else {
                trf(
                    "Flow “{0}” drafted a reply awaiting your confirmation.",
                    &[&flow_name],
                )
            },
            NotificationSeverity::Info,
        ),
        FlowNoticeKind::QuotaPaused => (
            tr("Automation paused: quota reserve").to_string(),
            if flow_name.is_empty() {
                tr("Waiting for agent quota to reset.").to_string()
            } else {
                trf(
                    "Flow “{0}” is waiting for agent quota to reset.",
                    &[&flow_name],
                )
            },
            NotificationSeverity::Warning,
        ),
        FlowNoticeKind::RegionBlocked => (
            tr("Automation paused: country check").to_string(),
            if flow_name.is_empty() {
                tr("Agents are blocked in the current country.").to_string()
            } else {
                trf(
                    "Flow “{0}” is paused while agents are blocked by the country check.",
                    &[&flow_name],
                )
            },
            NotificationSeverity::Warning,
        ),
        FlowNoticeKind::ResourcePaused => (
            tr("Automation paused").to_string(),
            if flow_name.is_empty() {
                n.body.clone()
            } else {
                trf(
                    "Flow “{0}” is paused waiting for system resources.",
                    &[&flow_name],
                )
            },
            NotificationSeverity::Info,
        ),
        FlowNoticeKind::DigestReady => {
            let label = n.metadata.get("label").map(String::as_str).unwrap_or("");
            let body = if label.is_empty() {
                tr("New items were added to the “While Flux was closed” digest.").to_string()
            } else {
                trf(
                    "“{0}” was added to the digest for manual review.",
                    &[&label],
                )
            };
            (
                tr("While Flux was closed").to_string(),
                body,
                NotificationSeverity::Info,
            )
        }
        FlowNoticeKind::KillSwitch => (
            tr("All automations stopped").to_string(),
            tr("Active runs were cancelled and queue draining is paused.").to_string(),
            NotificationSeverity::Warning,
        ),
        FlowNoticeKind::FlowError => (
            if flow_name.is_empty() {
                tr("Automation failed").to_string()
            } else {
                trf("Flow “{0}” failed", &[&flow_name])
            },
            n.body.clone(),
            NotificationSeverity::Error,
        ),
        FlowNoticeKind::FlowInfo => (n.title.clone(), n.body.clone(), NotificationSeverity::Info),
    }
}

/// The Automations window shows it by itself — a draft to approve over the canvas, a pause in the
/// header, the common stop above, the digest in the panel. What a flow tells the user and a
/// failure always get their card.
pub(in crate::model::service) fn shown_in_view(kind: FlowNoticeKind) -> bool {
    match kind {
        FlowNoticeKind::ApprovalNeeded
        | FlowNoticeKind::QuotaPaused
        | FlowNoticeKind::RegionBlocked
        | FlowNoticeKind::ResourcePaused
        | FlowNoticeKind::DigestReady
        | FlowNoticeKind::KillSwitch => true,
        FlowNoticeKind::FlowInfo | FlowNoticeKind::FlowError => false,
    }
}

pub(in crate::model::service) fn map_notice_kind(kind: FlowNoticeKind) -> PluginNoticeKind {
    match kind {
        FlowNoticeKind::ApprovalNeeded => PluginNoticeKind::ApprovalNeeded,
        FlowNoticeKind::QuotaPaused
        | FlowNoticeKind::RegionBlocked
        | FlowNoticeKind::ResourcePaused => PluginNoticeKind::Paused,
        FlowNoticeKind::DigestReady => PluginNoticeKind::DigestReady,
        FlowNoticeKind::KillSwitch => PluginNoticeKind::KillSwitch,
        FlowNoticeKind::FlowError => PluginNoticeKind::RunFailed,
        FlowNoticeKind::FlowInfo => PluginNoticeKind::Resumed,
    }
}
