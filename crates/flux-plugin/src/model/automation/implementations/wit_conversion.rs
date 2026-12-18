//! The automation values as the WIT's.

use crate::api::events::Event;
use crate::api::{
    ApprovalItem, AutomationEvent, EngineStatus, FlowNotice, NoticeKind, TriggerSub,
    automation as wit,
};

// --- Conversions to WIT types ---

pub(crate) fn to_wit_sub(sub: TriggerSub) -> wit::TriggerSubscription {
    wit::TriggerSubscription {
        trigger_id: sub.trigger_id,
        settings: sub.settings,
    }
}

/// An approval as the plugin API's `approval-item` (for `Event::FlowApproval`).
pub fn to_wit_approval(item: ApprovalItem) -> wit::ApprovalItem {
    wit::ApprovalItem {
        id: item.id,
        flow_id: item.flow_id,
        flow_name: item.flow_name,
        run_id: item.run_id,
        title: item.title,
        target: item.target,
        draft_text: item.draft_text,
        allow_edit: item.allow_edit,
        tainted: item.tainted,
        created_at_unix: item.created_at_unix,
        expires_at_unix: item.expires_at_unix,
    }
}

pub(crate) fn to_wit_notice(notice: FlowNotice) -> wit::FlowNotice {
    wit::FlowNotice {
        kind: match notice.kind {
            NoticeKind::Paused => wit::NoticeKind::Paused,
            NoticeKind::Resumed => wit::NoticeKind::Resumed,
            NoticeKind::ApprovalNeeded => wit::NoticeKind::ApprovalNeeded,
            NoticeKind::DigestReady => wit::NoticeKind::DigestReady,
            NoticeKind::RunFailed => wit::NoticeKind::RunFailed,
            NoticeKind::KillSwitch => wit::NoticeKind::KillSwitch,
        },
        flow_id: notice.flow_id,
        title: notice.title,
        body: notice.body,
        digest_id: notice.digest_id,
    }
}

pub(crate) fn to_wit_status(status: EngineStatus) -> wit::EngineStatus {
    wit::EngineStatus {
        kill_switch: status.kill_switch,
        flows: status
            .flows
            .into_iter()
            .map(|f| wit::FlowInfo {
                id: f.id,
                name: f.name,
                description: f.description,
                enabled: f.enabled,
                paused: f.paused,
                pause_reason: f.pause_reason,
                active_runs: f.active_runs,
                pending_approvals: f.pending_approvals,
                digest_count: f.digest_count,
            })
            .collect(),
        pending_approvals: status
            .pending_approvals
            .into_iter()
            .map(to_wit_approval)
            .collect(),
        digest: status
            .digest
            .into_iter()
            .map(|d| wit::DigestItem {
                id: d.id,
                flow_id: d.flow_id,
                flow_name: d.flow_name,
                label: d.label,
                reason: d.reason,
                count: d.count,
                added_at_unix: d.added_at_unix,
            })
            .collect(),
    }
}

pub(in crate::model::automation) fn to_wit_event(event: AutomationEvent) -> Event {
    match event {
        AutomationEvent::Approval(item) => Event::FlowApproval(to_wit_approval(item)),
        AutomationEvent::ApprovalResolved(id) => Event::FlowApprovalResolved(id),
        AutomationEvent::Notice(notice) => Event::FlowNotice(to_wit_notice(notice)),
        AutomationEvent::Changed => Event::FlowsChanged,
    }
}
