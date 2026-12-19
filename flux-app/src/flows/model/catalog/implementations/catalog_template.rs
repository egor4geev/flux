use flux_flow::model::DEFAULT_STALE_AFTER_SECS;
use flux_flow::{
    AgentNodeConfig, AgentSelection, ApprovalConfig, ApprovalMode, Flow, FluxOpConfig, GuardConfig,
    LayoutPoint, Node, NodeKind, PausePolicy, PluginActionConfig, QuietHours, QuotaRouterConfig,
    SandboxProfile, TriggerConfig, WorkKind,
};
use serde_json::json;

use crate::flows::model::catalog::{CatalogTemplate, default_action_templates, default_protected};
use crate::flows::model::geometry::{Pt, unique_node_id};
use crate::flows::templates::default_candidates;
use crate::i18n::tr;

impl CatalogTemplate {
    /// Materializes a fresh [`Node`] with a unique ID inside `flow` at `position`.
    pub(crate) fn instantiate(&self, flow: &Flow, position: Pt, agent_ids: &[String]) -> Node {
        let pos = LayoutPoint {
            x: position.x.round(),
            y: position.y.round(),
        };
        match self {
            Self::PluginTrigger {
                plugin_id,
                trigger_id,
                title,
                description,
            } => {
                let (coalesce, pause_policy) = match plugin_id.as_str() {
                    "flux.fluxgram" => (
                        Some("chat".to_string()),
                        PausePolicy::WaitUntilStaleThenDigest {
                            max_wait_secs: DEFAULT_STALE_AFTER_SECS,
                        },
                    ),
                    "flux.yandex" => (Some("key".to_string()), PausePolicy::QueueAndRun),
                    _ => (None, PausePolicy::QueueAndRun),
                };
                Node {
                    id: unique_node_id(flow, trigger_id),
                    title: title.clone(),
                    description: description.clone(),
                    position: pos,
                    kind: NodeKind::Trigger(TriggerConfig {
                        plugin_id: plugin_id.clone(),
                        trigger_id: trigger_id.clone(),
                        settings: json!({}),
                        filter_self: true,
                        stale_after_secs: DEFAULT_STALE_AFTER_SECS,
                        coalesce_key_path: coalesce,
                        pause_policy,
                        output_port: "out".into(),
                    }),
                }
            }
            Self::PluginAction {
                plugin_id,
                tool_name,
                title,
                description,
                write,
                target_arg,
                default_arguments,
                draft_field,
            } => {
                let (target_template, channel_template) =
                    default_action_templates(plugin_id, target_arg.as_deref());
                Node {
                    id: unique_node_id(flow, tool_name),
                    title: title.clone(),
                    description: description.clone(),
                    position: pos,
                    kind: NodeKind::PluginAction(PluginActionConfig {
                        plugin_id: plugin_id.clone(),
                        tool_name: tool_name.clone(),
                        arguments_template: default_arguments.clone(),
                        write: *write,
                        approval: ApprovalMode::RequireApproval,
                        target_template,
                        target_arg_field: target_arg.clone(),
                        channel_template,
                        draft_field: draft_field.clone(),
                        output_port: "done".into(),
                    }),
                }
            }
            Self::FastAiRouter => Node {
                id: unique_node_id(flow, "router"),
                title: tr("Fast AI Router").to_string(),
                description: tr("Classifies the event in a single turn and routes by branch")
                    .to_string(),
                position: pos,
                kind: NodeKind::Agent(AgentNodeConfig {
                    agent: AgentSelection::FromRouter,
                    sandbox: SandboxProfile::ReadOnly,
                    allow_git_push: false,
                    protected_branches: default_protected(),
                    project_override: None,
                    prompt: "Classify the incoming event {{trigger.text}} from {{trigger.sender}}. Pick \"reply\" if it requires a response, or \"ignore\" otherwise.".into(),
                    max_turns: 1,
                    timeout_secs: 45,
                    model: None,
                    effort: None,
                    reuse_session: false,
                    default_port: "ignore".into(),
                    branches: vec!["reply".into(), "ignore".into()],
                }),
            },
            Self::AgentSession => Node {
                id: unique_node_id(flow, "agent"),
                title: tr("Agent session").to_string(),
                description: tr("Runs an agent in project scope with sandbox rules")
                    .to_string(),
                position: pos,
                kind: NodeKind::Agent(AgentNodeConfig {
                    agent: AgentSelection::FromRouter,
                    sandbox: SandboxProfile::ReadOnly,
                    allow_git_push: false,
                    protected_branches: default_protected(),
                    project_override: None,
                    prompt: "Review the incoming event and draft a concise, helpful response:\n\n{{trigger.text}}".into(),
                    max_turns: 6,
                    timeout_secs: 180,
                    model: None,
                    effort: None,
                    reuse_session: true,
                    default_port: "done".into(),
                    branches: Vec::new(),
                }),
            },
            Self::QuotaRouter => Node {
                id: unique_node_id(flow, "quota"),
                title: tr("Limits and country").to_string(),
                description: tr("Picks an available agent while keeping quota in reserve")
                    .to_string(),
                position: pos,
                kind: NodeKind::QuotaRouter(QuotaRouterConfig {
                    agents: default_candidates(agent_ids),
                    work_kind: WorkKind::Chat,
                    requires_worktree: false,
                    keep_awake: false,
                    pause_policy: None,
                    ok_port: "ok".into(),
                    routes: Vec::new(),
                }),
            },
            Self::HumanApproval => Node {
                id: unique_node_id(flow, "approval"),
                title: tr("Human approval").to_string(),
                description: tr("Pauses the branch and sends a draft card to Pulse & Flux Remote")
                    .to_string(),
                position: pos,
                kind: NodeKind::Approval(ApprovalConfig {
                    mode: ApprovalMode::RequireApproval,
                    title_template: tr("Approve reply").to_string(),
                    channel_template: "{{trigger.chat_title}}".into(),
                    target_template: "{{trigger.chat}}".into(),
                    body_template: "{{last.text}}".into(),
                    allow_edit: true,
                }),
            },
            Self::AntiLoopGuard => Node {
                id: unique_node_id(flow, "guard"),
                title: tr("Filter & Anti-loop").to_string(),
                description: tr("Limits reply frequency, filters targets, and checks conditions")
                    .to_string(),
                position: pos,
                kind: NodeKind::Guard(GuardConfig {
                    allow_targets: Vec::new(),
                    deny_targets: Vec::new(),
                    cooldown_secs: 60,
                    max_streak: 3,
                    quiet_hours: None,
                    condition: None,
                }),
            },
            Self::QuietHoursGuard => Node {
                id: unique_node_id(flow, "quiet-hours"),
                title: tr("Quiet Hours").to_string(),
                description: tr("Pauses incoming events during night hours and queues them until morning")
                    .to_string(),
                position: pos,
                kind: NodeKind::Guard(GuardConfig {
                    allow_targets: Vec::new(),
                    deny_targets: Vec::new(),
                    cooldown_secs: 0,
                    max_streak: 0,
                    quiet_hours: Some(QuietHours {
                        start_hour: 23,
                        start_minute: 0,
                        end_hour: 9,
                        end_minute: 0,
                    }),
                    condition: None,
                }),
            },
            Self::TimerTrigger => Node {
                id: unique_node_id(flow, "schedule"),
                title: tr("Schedule / Timer").to_string(),
                description: tr("Runs the workflow periodically on an interval or cron schedule")
                    .to_string(),
                position: pos,
                kind: NodeKind::Trigger(TriggerConfig {
                    plugin_id: flux_flow::TIMER_PLUGIN_ID.into(),
                    trigger_id: flux_flow::TIMER_INTERVAL_TRIGGER.into(),
                    settings: json!({ "interval_mins": 60 }),
                    filter_self: false,
                    stale_after_secs: 0,
                    coalesce_key_path: None,
                    pause_policy: PausePolicy::DropWhilePaused,
                    output_port: "out".into(),
                }),
            },
            Self::NotifyOp => Node {
                id: unique_node_id(flow, "notify"),
                title: tr("Notification / Flux Remote").to_string(),
                description: tr("Posts an update in Flux and optionally forwards it to Flux Remote")
                    .to_string(),
                position: pos,
                kind: NodeKind::FluxOp(FluxOpConfig::Notify {
                    title_template: tr("Automation report").to_string(),
                    body_template: "{{last.text}}".into(),
                    also_remote: true,
                }),
            },
            Self::ProjectCheckOp => Node {
                id: unique_node_id(flow, "check"),
                title: tr("Project check").to_string(),
                description: tr("Runs tests or build check command to verify zero new errors")
                    .to_string(),
                position: pos,
                kind: NodeKind::FluxOp(FluxOpConfig::ProjectCheck {
                    command: "cargo test".into(),
                    timeout_secs: 300,
                }),
            },
            Self::GitWorktreeOp => Node {
                id: unique_node_id(flow, "worktree"),
                title: tr("Git worktree").to_string(),
                description: tr("Isolates background code tasks without switching your branch")
                    .to_string(),
                position: pos,
                kind: NodeKind::FluxOp(FluxOpConfig::GitWorktree {
                    branch_template: "fix/{{trigger.key}}".into(),
                    cleanup_on_finish: true,
                }),
            },
            Self::RouteProjectGroupOp => Node {
                id: unique_node_id(flow, "route-project"),
                title: tr("Project routing").to_string(),
                description: tr("Selects the target repository from a project group by event rules")
                    .to_string(),
                position: pos,
                kind: NodeKind::FluxOp(FluxOpConfig::RouteProjectGroup),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fast_ai_router_quiet_hours_and_notify_instantiate_valid_nodes() {
        let flow = crate::flows::templates::create_blank_flow(&[], None);
        let agents = vec!["claude".into(), "gemini".into()];

        let router =
            CatalogTemplate::FastAiRouter.instantiate(&flow, Pt::new(100.0, 100.0), &agents);
        assert!(matches!(
            &router.kind,
            NodeKind::Agent(cfg) if cfg.max_turns == 1 && cfg.branches == vec!["reply", "ignore"]
        ));

        let quiet =
            CatalogTemplate::QuietHoursGuard.instantiate(&flow, Pt::new(200.0, 100.0), &agents);
        assert!(matches!(
            &quiet.kind,
            NodeKind::Guard(cfg) if cfg.quiet_hours.is_some() && cfg.cooldown_secs == 0
        ));

        let notify = CatalogTemplate::NotifyOp.instantiate(&flow, Pt::new(300.0, 100.0), &agents);
        assert!(matches!(
            &notify.kind,
            NodeKind::FluxOp(FluxOpConfig::Notify {
                also_remote: true,
                ..
            })
        ));
    }
}
