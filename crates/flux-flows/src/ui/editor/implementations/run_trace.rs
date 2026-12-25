use std::collections::HashMap;

use flux_flow::{Flow, FlowId, NodeId, RunId, RunStatus};
use gpui::{App, Context};
use serde_json::Value;

use crate::service::LiveNodeState;
use crate::ui::editor::{
    FlowsView, InspectorTab, NodeTraceBadge, ResolvedTrace, format_duration_ms,
};
use flux_base::i18n::tr;

impl FlowsView {
    pub(in crate::ui) fn highlight_run(
        &mut self,
        flow_id: FlowId,
        run_id: RunId,
        cx: &mut Context<Self>,
    ) {
        let Some(model) = self.model(cx) else {
            return;
        };
        let (flow_exists, failed_node) = {
            let m = model.read(cx);
            let flow = m.snapshot().flows.iter().find(|f| f.id == flow_id);
            let exists = flow.is_some();
            let failed_node = flow.and_then(|flow| {
                let entry = m.recent_runs().iter().find(|r| r.run_id == run_id)?;
                if entry.status != RunStatus::Failed {
                    return None;
                }
                let candidate = m
                    .run_io_for(&run_id)
                    .and_then(|io| {
                        io.steps
                            .iter()
                            .rev()
                            .find(|s| s.error.is_some())
                            .map(|s| s.node_id.clone())
                    })
                    .or_else(|| entry.path.last().cloned())?;
                flow.nodes
                    .iter()
                    .any(|n| n.id == candidate)
                    .then_some(candidate)
            });
            (exists, failed_node)
        };
        if !flow_exists {
            return;
        }
        if self.selected_flow.as_ref() != Some(&flow_id) {
            self.select_flow(flow_id, cx);
        }
        if self.highlighted_run.as_ref() == Some(&run_id) {
            self.highlighted_run = None;
            self.open_run = None;
        } else {
            self.open_run = Some(run_id.clone());
            self.highlighted_run = Some(run_id);
            if let Some(node_id) = failed_node {
                self.select_node(node_id, true, cx);
                self.inspector_tab = InspectorTab::Data;
            }
        }
        cx.notify();
    }

    /// Shows the data of one step of a run: its path on the canvas, the block's «Data» beside it.
    pub(in crate::ui) fn show_run_step(
        &mut self,
        flow_id: FlowId,
        run_id: RunId,
        node_id: NodeId,
        cx: &mut Context<Self>,
    ) {
        if self.highlighted_run.as_ref() != Some(&run_id) {
            self.highlight_run(flow_id, run_id, cx);
        }
        self.select_node(node_id, true, cx);
        self.inspector_tab = InspectorTab::Data;
        cx.notify();
    }

    pub(in crate::ui) fn clear_trace(&mut self, cx: &mut Context<Self>) {
        self.highlighted_run = None;
        self.open_run = None;
        if let Some(flow_id) = self.selected_flow.clone()
            && let Some(model) = self.model(cx)
        {
            model.update(cx, |m, cx| m.clear_live_trace(&flow_id, cx));
        }
        cx.notify();
    }

    pub(in crate::ui) fn trigger_dry_run(&mut self, cx: &mut Context<Self>) {
        if self.dirty {
            self.save_current(false, cx);
        }
        let Some(model) = self.model(cx) else {
            return;
        };
        let Some(flow_id) = self.selected_flow.clone() else {
            return;
        };
        self.highlighted_run = None;
        let sample = self.dry_run_input.read(cx).text();
        model.update(cx, |m, cx| m.run_dry_run(flow_id, sample, cx));
    }

    pub(in crate::ui) fn stop_dry_run(&mut self, cx: &mut Context<Self>) {
        let (Some(model), Some(flow_id)) = (self.model(cx), self.selected_flow.clone()) else {
            return;
        };
        model.update(cx, |model, cx| model.stop_dry_run(&flow_id, cx));
        self.show_notice(tr("The test run was stopped"), false, cx);
    }

    /// Resolves the active canvas trace: selected Pulse run > live trace > last Dry Run report.
    pub(super) fn resolve_trace(&self, flow: &Flow, cx: &App) -> Option<ResolvedTrace> {
        let model = self.model(cx)?;
        let m = model.read(cx);

        if let Some(run_id) = &self.highlighted_run
            && let Some(entry) = m
                .recent_runs()
                .iter()
                .find(|r| &r.run_id == run_id && r.flow_id == flow.id)
        {
            let mut nodes = HashMap::new();
            let last_idx = entry.path.len().saturating_sub(1);
            for (idx, nid) in entry.path.iter().enumerate() {
                let dur = entry
                    .step_durations_ms
                    .iter()
                    .find(|(id, _)| id == nid)
                    .map(|(_, ms)| *ms)
                    .unwrap_or(0);
                let (state, label) =
                    if idx == last_idx && entry.status == RunStatus::WaitingApproval {
                        (
                            LiveNodeState::WaitingApproval,
                            tr("Waiting approval").to_string(),
                        )
                    } else if idx == last_idx && entry.status == RunStatus::Paused {
                        (LiveNodeState::Paused, tr("Paused").to_string())
                    } else if idx == last_idx && entry.status == RunStatus::Failed {
                        (LiveNodeState::Failed, tr("Failed").to_string())
                    } else if idx == last_idx && entry.status == RunStatus::Rejected {
                        (LiveNodeState::Rejected, tr("Rejected").to_string())
                    } else {
                        let lbl = if dur > 0 {
                            format_duration_ms(dur)
                        } else {
                            "OK".to_string()
                        };
                        (LiveNodeState::Done { duration_ms: dur }, lbl)
                    };
                nodes.insert(nid.clone(), NodeTraceBadge { state, label });
            }
            return Some(ResolvedTrace {
                run_id: Some(entry.run_id.clone()),
                is_dry_run: false,
                running: false,
                selected_agent: entry.agent_id.clone(),
                nodes,
                edges: entry.edges.iter().cloned().collect(),
            });
        }

        if let Some(live) = m.live_trace(&flow.id) {
            let mut nodes = HashMap::new();
            for (nid, st) in &live.node_states {
                let label = match st {
                    LiveNodeState::Running => tr("In progress").to_string(),
                    LiveNodeState::Done { duration_ms } => {
                        if *duration_ms > 0 {
                            format_duration_ms(*duration_ms)
                        } else {
                            "OK".to_string()
                        }
                    }
                    LiveNodeState::WaitingApproval => tr("Waiting approval").to_string(),
                    LiveNodeState::Paused => tr("Paused").to_string(),
                    LiveNodeState::Rejected => tr("Rejected").to_string(),
                    LiveNodeState::Failed => tr("Failed").to_string(),
                };
                nodes.insert(
                    nid.clone(),
                    NodeTraceBadge {
                        state: st.clone(),
                        label,
                    },
                );
            }
            return Some(ResolvedTrace {
                run_id: Some(live.run_id.clone()),
                is_dry_run: live.dry_run,
                running: live.running,
                selected_agent: live.selected_agent.clone(),
                nodes,
                edges: live.traversed_edges.clone(),
            });
        }

        if let Some(report) = m.last_dry_run(&flow.id) {
            let mut nodes = HashMap::new();
            for nid in &report.visited_nodes {
                let step = report.steps.iter().find(|s| &s.node_id == nid);
                let dur = step.map_or(0, |s| s.duration_ms);
                let is_err = step.is_some_and(|s| s.error.is_some());
                let is_paused = step
                    .is_some_and(|s| s.output.get("paused").and_then(Value::as_bool) == Some(true));
                let (state, label) = if is_err {
                    (LiveNodeState::Failed, tr("Failed").to_string())
                } else if is_paused {
                    (LiveNodeState::Paused, tr("Paused").to_string())
                } else {
                    let lbl = if dur > 0 {
                        format_duration_ms(dur)
                    } else {
                        "OK".to_string()
                    };
                    (LiveNodeState::Done { duration_ms: dur }, lbl)
                };
                nodes.insert(nid.clone(), NodeTraceBadge { state, label });
            }
            return Some(ResolvedTrace {
                run_id: Some(report.run_id.clone()),
                is_dry_run: true,
                running: false,
                selected_agent: report.selected_agent.clone(),
                nodes,
                edges: report.traversed_edges.iter().cloned().collect(),
            });
        }

        None
    }
}
