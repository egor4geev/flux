use crate::model::service::{FlowsModel, LiveFlowTrace, LiveNodeState, flow_grants};
use flux_agents::session::FlowSessionPolicy;
use flux_flow::{AgentRunRequest, RunStatus};
use gpui::App;
use std::path::PathBuf;
impl LiveFlowTrace {
    pub(super) fn finish(&mut self, status: &RunStatus, dry_run: bool) {
        if !dry_run {
            use flux_base::telemetry::{Metric, record};
            match status {
                RunStatus::Completed => record(Metric::FlowSuccess),
                RunStatus::Failed => record(Metric::FlowFail),
                _ => (),
            }
        }
        self.running = false;
        self.status = Some(status.clone());
        match status {
            RunStatus::Failed => {
                for state in self.node_states.values_mut() {
                    if *state == LiveNodeState::Running {
                        *state = LiveNodeState::Failed;
                    }
                }
            }
            RunStatus::Rejected => {
                for state in self.node_states.values_mut() {
                    if *state == LiveNodeState::Running {
                        *state = LiveNodeState::Rejected;
                    }
                }
            }
            RunStatus::Paused => {
                for state in self.node_states.values_mut() {
                    if *state == LiveNodeState::Running {
                        *state = LiveNodeState::Paused;
                    }
                }
            }
            _ => {
                // Clear any stale Running badges after Cancelled / Skipped.
                self.node_states
                    .retain(|_, st| !matches!(st, LiveNodeState::Running));
            }
        }
    }
}
impl FlowsModel {
    pub(super) fn session_policy(
        &self,
        request: &AgentRunRequest,
        is_read_only: bool,
        worktree_root: Option<PathBuf>,
        cx: &App,
    ) -> FlowSessionPolicy {
        if request.policy.tainted_by_foreign_text {
            flux_base::telemetry::record(flux_base::telemetry::Metric::FlowTaint);
        }
        FlowSessionPolicy {
            read_only: is_read_only,
            tainted: request.policy.tainted_by_foreign_text,
            allow_workspace_tools: !request.policy.tainted_by_foreign_text
                && request.project_path.is_some(),
            origin_plugin_id: request.policy.origin_plugin_id.clone(),
            origin_target: request.policy.origin_target.clone(),
            worktree_root,
            allow_git_push: request.policy.allow_git_push,
            protected_branches: request.policy.protected_branches.clone(),
            grants: self
                .snapshot
                .flows
                .iter()
                .find(|f| f.id == request.flow_id)
                .map(|flow| flow_grants(flow, cx))
                .unwrap_or_default(),
            private: request.private,
        }
    }
}
