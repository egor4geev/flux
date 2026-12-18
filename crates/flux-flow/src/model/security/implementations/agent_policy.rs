//! The sandbox an agent node runs in, from the run's taint and the node's profile, and the
//! branches it may push to.

use flux_agent::ModeRole;

use crate::model::SandboxProfile;
use crate::model::security::{EffectiveAgentPolicy, RunSecurityContext};

/// Computes the exact Flux-enforced sandbox policy for an agent node.
pub fn effective_agent_policy(
    ctx: &RunSecurityContext,
    requested_sandbox: SandboxProfile,
    requested_git_push: bool,
    protected_branches: &[String],
) -> EffectiveAgentPolicy {
    match requested_sandbox {
        SandboxProfile::ReadOnly | SandboxProfile::Plan => EffectiveAgentPolicy {
            mode_role: ModeRole::Default,
            allow_file_edits: false,
            allow_shell_writes: false,
            allow_git_push: false,
            protected_branches: protected_branches.to_vec(),
            tainted_by_foreign_text: ctx.tainted_by_foreign_text,
            origin_plugin_id: ctx.origin_plugin_id.clone(),
            origin_target: ctx.origin_target.clone(),
            allowed_autonomous_target: if ctx.flow_full_autonomy_confirmed && !ctx.did_write_code {
                ctx.origin_target.clone()
            } else {
                None
            },
        },
        SandboxProfile::WorktreeCode => {
            // Foreign-text runs may work inside an isolated worktree (with every outbound action
            // forced through human approval), OR never get autonomous git push.
            // Full autonomous code + push is strictly reserved for untainted (Author) runs.
            let allow_git_push = requested_git_push && !ctx.tainted_by_foreign_text;
            EffectiveAgentPolicy {
                mode_role: ModeRole::AcceptEdits,
                allow_file_edits: true,
                allow_shell_writes: true,
                allow_git_push,
                protected_branches: protected_branches.to_vec(),
                tainted_by_foreign_text: ctx.tainted_by_foreign_text,
                origin_plugin_id: ctx.origin_plugin_id.clone(),
                origin_target: ctx.origin_target.clone(),
                allowed_autonomous_target: None,
            }
        }
    }
}

/// Checks whether pushing to `branch` is allowed under `policy`.
pub fn is_git_push_allowed(policy: &EffectiveAgentPolicy, branch: &str) -> bool {
    if !policy.allow_git_push {
        return false;
    }
    let normalized = branch
        .trim()
        .strip_prefix("refs/heads/")
        .unwrap_or(branch.trim());
    if normalized.is_empty() {
        return false;
    }
    !policy
        .protected_branches
        .iter()
        .any(|protected| protected.eq_ignore_ascii_case(normalized))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event::EventSource;

    #[test]
    fn author_task_allows_worktree_code_and_push_except_protected_branches() {
        let ctx = RunSecurityContext::from_event(
            EventSource::Author,
            Some("flux.yandex".into()),
            Some("FLUX-500".into()),
            true,
        );
        let policy = effective_agent_policy(
            &ctx,
            SandboxProfile::WorktreeCode,
            true,
            &["main".into(), "pre-release".into()],
        );
        assert_eq!(policy.mode_role, ModeRole::AcceptEdits);
        assert!(policy.allow_git_push);
        assert!(is_git_push_allowed(&policy, "fix/FLUX-500"));
        assert!(!is_git_push_allowed(&policy, "main"));
        assert!(!is_git_push_allowed(&policy, "refs/heads/main"));
        assert!(!is_git_push_allowed(&policy, "pre-release"));
    }
}
