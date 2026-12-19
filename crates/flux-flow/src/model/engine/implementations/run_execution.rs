use crate::model::engine::RunExecution;
use crate::queue::PausedCheckpoint;

impl RunExecution {
    pub(in crate::model::engine) fn to_checkpoint(&self) -> PausedCheckpoint {
        PausedCheckpoint {
            run_id: self.run_id.clone(),
            resume_nodes: self.paused_at_nodes.clone(),
            context_key: self.context_key.clone(),
            work_kind: self.work_kind,
            selected_agent: self.selected_agent.as_ref().map(|a| a.as_str().to_string()),
            security: self.security.clone(),
            variables: self.variables.clone(),
            path: self.path.clone(),
            edges: self.edges.clone(),
            step_durations_ms: self.step_durations_ms.clone(),
            started_at_unix: self.started_at_unix,
            did_send_action: self.did_send_action,
            has_prior_steps: self.has_prior_steps,
            resolved_project: self.resolved_project.clone(),
            active_worktrees: self.active_worktrees.clone(),
            touched_private_target: self.touched_private_target,
        }
    }
}
