//! Foreign-text taint tracking and sandbox enforcement (ADR-045).
//!
//! Security boundaries are enforced by Flux code — never by prompts:
//! 1. Any run triggered by [`EventSource::OtherPerson`] is permanently marked
//!    `tainted_by_foreign_text = true`.
//! 2. Full autonomy with code modification and `git push` is allowed **only** for the user's own
//!    tasks (`!tainted`). A tainted run can never perform an autonomous `git push`, and protected
//!    branches (`main`, `master`, `pre-release`, …) are always blocked from autonomous push.
//! 3. If a tainted run edits code (`did_write_code`), **every** outbound write action — both
//!    `PluginAction` nodes and `write = true` plugin tools invoked directly by the agent — MUST
//!    go through human approval, regardless of node `FullAutonomy` or `plugins.confirm_tools = false`.
//! 4. If a tainted run is strictly read-only (`!did_write_code`) and the user explicitly enabled
//!    `FullAutonomy` on the flow and action, an autonomous outbound reply is allowed **only** to
//!    the triggering event's own chat or task (`target == origin_target`). Any other target (or
//!    unknown target) is forced through human approval.

use flux_agent::ModeRole;
use serde::{Deserialize, Serialize};

use crate::event::EventSource;
use crate::model::{ApprovalMode, SandboxProfile};

/// Security context carried monotonically through a single flow run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunSecurityContext {
    /// True once any foreign-authored text has entered this run. Never cleared.
    pub tainted_by_foreign_text: bool,
    /// True once any node in this run has executed with code-writing capability.
    pub did_write_code: bool,
    /// Whether the user explicitly confirmed full-autonomy mode on this flow.
    pub flow_full_autonomy_confirmed: bool,
    /// Originating plugin ID from the trigger event (e.g. `"flux.fluxgram"`).
    /// Compared strictly alongside [`origin_target`] so an event from plugin A can never
    /// authorize an autonomous action on plugin B.
    #[serde(default)]
    pub origin_plugin_id: Option<String>,
    /// Originating chat or task ID from the trigger event in the exact form the plugin's tools
    /// accept (e.g. `"1:-100123"` for FluxGram or `"FLUX-412"` for Tracker).
    pub origin_target: Option<String>,
    /// Set when an explicit `Approval` node was approved by a human, cleared as soon as any
    /// subsequent `Agent` node runs (preventing post-approval mutation from bypassing review).
    pub human_approved_draft: Option<ApprovedDraftGrant>,
}

/// Proof that a human approved a specific outbound draft on an upstream `Approval` node.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApprovedDraftGrant {
    pub approval_id: String,
    pub target: Option<String>,
    pub text: String,
}

impl RunSecurityContext {
    pub fn from_event(
        source: EventSource,
        origin_plugin_id: Option<String>,
        origin_target: Option<String>,
        flow_full_autonomy_confirmed: bool,
    ) -> Self {
        Self {
            tainted_by_foreign_text: source == EventSource::OtherPerson,
            did_write_code: false,
            flow_full_autonomy_confirmed,
            origin_plugin_id,
            origin_target,
            human_approved_draft: None,
        }
    }

    /// Marks the run tainted (monotonic — cannot be undone).
    pub fn mark_tainted(&mut self) {
        self.tainted_by_foreign_text = true;
    }

    /// Invalidates any upstream human-approval grant (called whenever an agent runs after approval).
    pub fn invalidate_human_approval(&mut self) {
        self.human_approved_draft = None;
    }
}

/// Concrete permission profile Flux enforces on an agent session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EffectiveAgentPolicy {
    /// Semantic mode role requested from the agent factory (`ModeRole::Default` for read-only
    /// runs so every tool call not blocked at CLI level goes through Flux's permission handler,
    /// or `AcceptEdits` for worktree code).
    pub mode_role: ModeRole,
    /// Whether file edits inside the isolated worktree are allowed.
    pub allow_file_edits: bool,
    /// Whether shell commands with side effects are allowed (inside the isolated worktree).
    pub allow_shell_writes: bool,
    /// Whether `git push` is permitted without explicit human approval.
    pub allow_git_push: bool,
    /// Branches that must never be pushed to autonomously.
    pub protected_branches: Vec<String>,
    /// Mirrors whether this session is tainted by foreign text.
    pub tainted_by_foreign_text: bool,
    /// Originating plugin ID for pinning plugin read tools in tainted sessions.
    #[serde(default)]
    pub origin_plugin_id: Option<String>,
    /// Originating chat/task target for pinning plugin read tools in tainted sessions.
    #[serde(default)]
    pub origin_target: Option<String>,
    /// Target chat/task allowed for autonomous write tools in read-only tainted sessions
    /// (only `Some` when read-only, tainted, and flow confirmed full autonomy).
    pub allowed_autonomous_target: Option<String>,
}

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

/// Decision made by Flux before executing an outbound write action or plugin `write = true` tool.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ApprovalDecision {
    /// Execute without showing an approval card (still recorded in run trace/steps).
    AutoApprove,
    /// Execute without showing a second card because an upstream human approval grant matched
    /// both concrete target and concrete text; the caller MUST consume the grant immediately.
    AutoApproveByGrant,
    /// Pause and require explicit human approval (overrides `plugins.confirm_tools = false`).
    RequireApproval { reason: ApprovalReason },
}

/// Why an outbound write requires human approval.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ApprovalReason {
    /// Node or action is configured with `ApprovalMode::RequireApproval`.
    NodePolicy,
    /// Flow has not had full autonomy explicitly confirmed by the user.
    AutonomyNotConfirmed,
    /// Run received foreign text and wrote/modified code: all outbound actions require approval.
    ForeignTextWithCodeWrite,
    /// Run received foreign text and attempts to send outside the triggering chat or task.
    ForeignTextCrossTarget,
    /// Run received foreign text and destination target could not be verified as the origin.
    ForeignTextUnknownTarget,
}

impl ApprovalReason {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NodePolicy => "approval required by node settings",
            Self::AutonomyNotConfirmed => "full autonomy is not confirmed on this flow",
            Self::ForeignTextWithCodeWrite => {
                "foreign text entered a code-writing run: human approval is required"
            }
            Self::ForeignTextCrossTarget => {
                "foreign text rule: autonomous reply is restricted to the triggering chat or task"
            }
            Self::ForeignTextUnknownTarget => {
                "foreign text rule: destination target could not be matched to the triggering event"
            }
        }
    }
}

/// Single source of truth used for BOTH `PluginAction` nodes and in-session MCP `write = true`
/// plugin tools (including `tools::confirm` interception in Part 2).
///
/// Always stronger than the global `plugins.confirm_tools = false` toggle.
///
/// When `grant_consumed` is returned as `true` inside [`ApprovalDecision::AutoApproveByGrant`],
/// the caller MUST consume `ctx.human_approved_draft` so one approval covers at most one action.
pub fn evaluate_outbound_write(
    ctx: &RunSecurityContext,
    is_write_tool: bool,
    node_mode: ApprovalMode,
    action_plugin_id: &str,
    target: Option<&str>,
    draft_text: Option<&str>,
) -> ApprovalDecision {
    if !is_write_tool {
        return ApprovalDecision::AutoApprove;
    }

    // Strict, single-use grant check: an upstream human approval matches ONLY when BOTH target
    // and draft text are concrete (`Some`) and match identically. Never wildcard `None`.
    if let Some(grant) = &ctx.human_approved_draft
        && let (Some(grant_target), Some(actual_target), Some(actual_text)) =
            (grant.target.as_deref(), target, draft_text)
        && !grant_target.is_empty()
        && grant_target == actual_target
        && grant.text == actual_text
    {
        return ApprovalDecision::AutoApproveByGrant;
    }

    if node_mode == ApprovalMode::RequireApproval {
        return ApprovalDecision::RequireApproval {
            reason: ApprovalReason::NodePolicy,
        };
    }

    if !ctx.flow_full_autonomy_confirmed {
        return ApprovalDecision::RequireApproval {
            reason: ApprovalReason::AutonomyNotConfirmed,
        };
    }

    if ctx.tainted_by_foreign_text {
        if ctx.did_write_code {
            return ApprovalDecision::RequireApproval {
                reason: ApprovalReason::ForeignTextWithCodeWrite,
            };
        }
        let same_plugin = ctx
            .origin_plugin_id
            .as_deref()
            .is_some_and(|origin_plugin| {
                !origin_plugin.is_empty() && origin_plugin == action_plugin_id
            });
        match (same_plugin, ctx.origin_target.as_deref(), target) {
            (true, Some(origin), Some(dest)) if !origin.is_empty() && origin == dest => {
                return ApprovalDecision::AutoApprove;
            }
            (_, Some(_), Some(_)) => {
                return ApprovalDecision::RequireApproval {
                    reason: ApprovalReason::ForeignTextCrossTarget,
                };
            }
            _ => {
                return ApprovalDecision::RequireApproval {
                    reason: ApprovalReason::ForeignTextUnknownTarget,
                };
            }
        }
    }

    ApprovalDecision::AutoApprove
}

/// Evaluates whether an agent session's direct call to a `write = true` plugin MCP tool may be
/// auto-confirmed without a card. Uses the exact same foreign-text rules as `PluginAction` nodes.
pub fn evaluate_agent_write_tool_call(
    policy: &EffectiveAgentPolicy,
    node_approval_mode: ApprovalMode,
    flow_full_autonomy_confirmed: bool,
    action_plugin_id: &str,
    target: Option<&str>,
) -> ApprovalDecision {
    if node_approval_mode == ApprovalMode::RequireApproval {
        return ApprovalDecision::RequireApproval {
            reason: ApprovalReason::NodePolicy,
        };
    }
    if !flow_full_autonomy_confirmed {
        return ApprovalDecision::RequireApproval {
            reason: ApprovalReason::AutonomyNotConfirmed,
        };
    }
    if policy.tainted_by_foreign_text {
        if policy.allow_file_edits {
            return ApprovalDecision::RequireApproval {
                reason: ApprovalReason::ForeignTextWithCodeWrite,
            };
        }
        let same_plugin = policy
            .origin_plugin_id
            .as_deref()
            .is_some_and(|origin_plugin| {
                !origin_plugin.is_empty() && origin_plugin == action_plugin_id
            });
        match (
            same_plugin,
            policy.allowed_autonomous_target.as_deref(),
            target,
        ) {
            (true, Some(origin), Some(dest)) if !origin.is_empty() && origin == dest => {
                return ApprovalDecision::AutoApprove;
            }
            (_, Some(_), Some(_)) => {
                return ApprovalDecision::RequireApproval {
                    reason: ApprovalReason::ForeignTextCrossTarget,
                };
            }
            _ => {
                return ApprovalDecision::RequireApproval {
                    reason: ApprovalReason::ForeignTextUnknownTarget,
                };
            }
        }
    }
    ApprovalDecision::AutoApprove
}

/// Extracts and verifies the effective destination target of a `PluginAction` directly against
/// its rendered JSON arguments so a spoofed `target_template` cannot redirect an autonomous
/// same-chat reply to another chat or task.
///
/// Returns `None` if the actual arguments disagree with `target_template`, if a destination
/// argument field disagrees with another destination field, or if no concrete destination can be
/// determined.
pub fn resolve_verified_action_target(
    rendered_args: &serde_json::Value,
    target_arg_field: Option<&str>,
    target_template: Option<&str>,
) -> Option<String> {
    // 1. If a specific destination argument field is declared, read it directly.
    if let Some(field) = target_arg_field {
        let arg_val = crate::template::lookup_path(rendered_args, field)?;
        let actual = crate::template::value_to_string(arg_val);
        let actual = actual.trim().to_string();
        if actual.is_empty() {
            return None;
        }
        if let Some(tpl) = target_template.map(str::trim).filter(|s| !s.is_empty())
            && tpl != actual
        {
            return None;
        }
        return Some(actual);
    }

    // 2. Otherwise inspect standard destination fields in `rendered_args`.
    const DEST_KEYS: &[&str] = &[
        "chat",
        "chat_id",
        "key",
        "issue",
        "task",
        "task_key",
        "target",
        "recipient",
        "to",
        "channel",
    ];
    let mut arg_targets = Vec::new();
    if let Some(obj) = rendered_args.as_object() {
        for key in DEST_KEYS {
            if let Some(v) = obj.get(*key) {
                let s = crate::template::value_to_string(v);
                let s = s.trim().to_string();
                if !s.is_empty() {
                    arg_targets.push(s);
                }
            }
        }
    }

    match (
        arg_targets.as_slice(),
        target_template.map(str::trim).filter(|s| !s.is_empty()),
    ) {
        // Every destination field in arguments must match identically with each other and with
        // target_template — never strip `:` prefixes (FluxGram keys are `<account>:<chat_id>`).
        ([first, rest @ ..], Some(tpl)) => {
            if rest.iter().all(|other| other == first) && tpl == first {
                Some(tpl.to_string())
            } else {
                None
            }
        }
        ([first, rest @ ..], None) => {
            if rest.iter().all(|other| other == first) {
                Some(first.clone())
            } else {
                None
            }
        }
        // No destination field found in arguments: never trust target_template alone if arguments
        // are non-empty (prevents hiding destination under an unrecognized key).
        ([], _) => None,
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

    #[test]
    fn foreign_text_read_only_allows_autonomous_reply_only_to_origin_target() {
        let ctx = RunSecurityContext::from_event(
            EventSource::OtherPerson,
            Some("flux.fluxgram".into()),
            Some("acc1:-100123".into()),
            true,
        );

        // Same plugin + exact same account:chat with FullAutonomy -> allowed.
        assert_eq!(
            evaluate_outbound_write(
                &ctx,
                true,
                ApprovalMode::FullAutonomy,
                "flux.fluxgram",
                Some("acc1:-100123"),
                Some("hello"),
            ),
            ApprovalDecision::AutoApprove
        );

        // Different FluxGram account with same chat suffix -> forced approval!
        assert_eq!(
            evaluate_outbound_write(
                &ctx,
                true,
                ApprovalMode::FullAutonomy,
                "flux.fluxgram",
                Some("acc2:-100123"),
                Some("cross-account"),
            ),
            ApprovalDecision::RequireApproval {
                reason: ApprovalReason::ForeignTextCrossTarget
            }
        );

        // Different plugin even with identical target string -> forced approval!
        assert_eq!(
            evaluate_outbound_write(
                &ctx,
                true,
                ApprovalMode::FullAutonomy,
                "flux.yandex",
                Some("acc1:-100123"),
                Some("cross-plugin"),
            ),
            ApprovalDecision::RequireApproval {
                reason: ApprovalReason::ForeignTextCrossTarget
            }
        );

        // Prompt injection attempting to message another chat -> forced approval!
        assert_eq!(
            evaluate_outbound_write(
                &ctx,
                true,
                ApprovalMode::FullAutonomy,
                "flux.fluxgram",
                Some("acc1:-100999"),
                Some("leaked"),
            ),
            ApprovalDecision::RequireApproval {
                reason: ApprovalReason::ForeignTextCrossTarget
            }
        );

        // Unknown destination -> forced approval!
        assert_eq!(
            evaluate_outbound_write(
                &ctx,
                true,
                ApprovalMode::FullAutonomy,
                "flux.fluxgram",
                None,
                Some("hi"),
            ),
            ApprovalDecision::RequireApproval {
                reason: ApprovalReason::ForeignTextUnknownTarget
            }
        );

        // Verify resolve_verified_action_target never strips `:` prefixes across accounts.
        assert_eq!(
            resolve_verified_action_target(
                &serde_json::json!({ "chat": "acc2:-100123", "text": "hi" }),
                Some("chat"),
                Some("acc1:-100123"),
            ),
            None
        );
    }

    #[test]
    fn foreign_text_with_code_write_forces_approval_even_on_same_target_and_blocks_push() {
        let mut ctx = RunSecurityContext::from_event(
            EventSource::OtherPerson,
            Some("flux.yandex".into()),
            Some("FLUX-412".into()),
            true,
        );
        let policy = effective_agent_policy(
            &ctx,
            SandboxProfile::WorktreeCode,
            true,
            &["main".into(), "pre-release".into()],
        );
        // Autonomous git push is always blocked on foreign text.
        assert!(!policy.allow_git_push);
        assert!(!is_git_push_allowed(&policy, "fix/FLUX-412"));

        ctx.did_write_code = true;
        // Even targeting the triggering task with FullAutonomy -> forced approval.
        assert_eq!(
            evaluate_outbound_write(
                &ctx,
                true,
                ApprovalMode::FullAutonomy,
                "flux.yandex",
                Some("FLUX-412"),
                Some("Fixed!"),
            ),
            ApprovalDecision::RequireApproval {
                reason: ApprovalReason::ForeignTextWithCodeWrite
            }
        );
    }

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

    #[test]
    fn human_approval_grant_prevents_double_prompt_and_clears_after_agent() {
        let mut ctx = RunSecurityContext::from_event(
            EventSource::OtherPerson,
            Some("flux.fluxgram".into()),
            Some("acc1:-100123".into()),
            false,
        );
        ctx.did_write_code = true;
        ctx.human_approved_draft = Some(ApprovedDraftGrant {
            approval_id: "appr-1".into(),
            target: Some("acc1:-100123".into()),
            text: "Approved text".into(),
        });

        // Exact approved draft with matching concrete target goes straight through (single-use grant).
        assert_eq!(
            evaluate_outbound_write(
                &ctx,
                true,
                ApprovalMode::RequireApproval,
                "flux.fluxgram",
                Some("acc1:-100123"),
                Some("Approved text"),
            ),
            ApprovalDecision::AutoApproveByGrant
        );

        // Draftless write action must NEVER match a grant!
        assert_eq!(
            evaluate_outbound_write(
                &ctx,
                true,
                ApprovalMode::RequireApproval,
                "flux.fluxgram",
                Some("acc1:-100123"),
                None,
            ),
            ApprovalDecision::RequireApproval {
                reason: ApprovalReason::NodePolicy
            }
        );

        // Grant with `target: None` must NEVER match any target!
        let mut targetless = ctx.clone();
        targetless.human_approved_draft.as_mut().unwrap().target = None;
        assert_eq!(
            evaluate_outbound_write(
                &targetless,
                true,
                ApprovalMode::RequireApproval,
                "flux.fluxgram",
                Some("acc1:-100999"),
                Some("Approved text"),
            ),
            ApprovalDecision::RequireApproval {
                reason: ApprovalReason::NodePolicy
            }
        );

        // Mutated text does NOT match grant -> requires fresh approval.
        assert_eq!(
            evaluate_outbound_write(
                &ctx,
                true,
                ApprovalMode::RequireApproval,
                "flux.fluxgram",
                Some("acc1:-100123"),
                Some("Different text"),
            ),
            ApprovalDecision::RequireApproval {
                reason: ApprovalReason::NodePolicy
            }
        );

        // Subsequent agent run invalidates the grant.
        ctx.invalidate_human_approval();
        assert_eq!(
            evaluate_outbound_write(
                &ctx,
                true,
                ApprovalMode::RequireApproval,
                "flux.fluxgram",
                Some("acc1:-100123"),
                Some("Approved text"),
            ),
            ApprovalDecision::RequireApproval {
                reason: ApprovalReason::NodePolicy
            }
        );
    }
}
