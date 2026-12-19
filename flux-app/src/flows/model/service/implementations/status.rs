use flux_flow::EngineSnapshot;
use flux_plugin::automation::{DigestItem, EngineStatus, FlowInfo};

use crate::flows::model::service::{
    digest_reason_label, flow_name_of, pause_reason_label, to_plugin_approval,
};

pub(in crate::flows::model::service) fn build_engine_status(
    snapshot: &EngineSnapshot,
) -> EngineStatus {
    let flows = snapshot
        .flows
        .iter()
        .map(|flow| {
            let active_runs = snapshot
                .active_flow_ids
                .iter()
                .filter(|id| *id == &flow.id)
                .count() as u32;
            let pending_approvals = snapshot
                .pending_approvals
                .iter()
                .filter(|a| a.flow_id == flow.id)
                .count() as u32;
            let digest_count = snapshot
                .digest
                .iter()
                .filter(|d| d.flow_id == flow.id)
                .count() as u32;
            let paused_item = snapshot.paused_queue.iter().find(|q| q.flow_id == flow.id);
            FlowInfo {
                id: flow.id.0.clone(),
                name: flow.name.clone(),
                description: flow.description.clone(),
                enabled: flow.enabled,
                paused: paused_item.is_some(),
                pause_reason: paused_item.map(|q| pause_reason_label(&q.reason)),
                active_runs,
                pending_approvals,
                digest_count,
            }
        })
        .collect();
    let pending_approvals = snapshot
        .pending_approvals
        .iter()
        .map(|a| to_plugin_approval(a, snapshot))
        .collect();
    let digest = snapshot
        .digest
        .iter()
        .map(|d| DigestItem {
            id: d.digest_id.clone(),
            flow_id: d.flow_id.0.clone(),
            flow_name: flow_name_of(snapshot, &d.flow_id).to_string(),
            label: d.event.label.clone(),
            reason: digest_reason_label(&d.reason).to_string(),
            count: d.coalesced_count,
            added_at_unix: d.added_at_unix,
        })
        .collect();
    EngineStatus {
        kill_switch: snapshot.kill_switch,
        flows,
        pending_approvals,
        digest,
    }
}
