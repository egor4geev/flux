//! Outbound writes of a run: plugin actions and write tools an agent calls, which need human
//! approval, and the verified target of an action.

use crate::model::ApprovalMode;
use crate::model::security::{
    ApprovalDecision, ApprovalReason, EffectiveAgentPolicy, RunSecurityContext,
};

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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event::EventSource;
    use crate::model::SandboxProfile;
    use crate::model::security::{ApprovedDraftGrant, effective_agent_policy, is_git_push_allowed};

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
