//! Built-in Part 2 automation templates and synthetic dry-run event builders (ADR-045).
//!
//! Every template creates a valid, acyclic [`Flow`] with safe defaults:
//! - Disabled on creation until the user configures and enables it.
//! - `SandboxProfile::ReadOnly` (Part 2 scope).
//! - `ApprovalMode::RequireApproval` by default (never autonomous without explicit confirmation).
//! - `filter_self = true` anti-loop protection and per-target cooldown / streak limits.
//! - Clean layout coordinates ready for the Part 3 visual canvas.

use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;

use flux_flow::model::{DEFAULT_STALE_AFTER_SECS, FLOW_SCHEMA_VERSION};
use flux_flow::{
    AgentCandidate, AgentNodeConfig, AgentSelection, ApprovalConfig, ApprovalMode, Edge, EdgeId,
    EventSource, Flow, FlowId, FlowScope, GuardConfig, LayoutPoint, Node, NodeId, NodeKind,
    PausePolicy, PluginActionConfig, QuotaRouterConfig, SandboxProfile, TriggerConfig,
    TriggerEvent, WorkKind, Zone, ZoneTone,
};
use serde_json::json;

use crate::i18n::tr;

/// Built-in templates offered in the Automations view ("+ New Flow").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TemplateKind {
    /// FluxGram message / mention / DM → Guard → QuotaRouter → Read-only Agent → Approval → send_message.
    TelegramResponder,
    /// Yandex Tracker summon / assignment → Guard → QuotaRouter → Read-only Agent → Approval → add_comment.
    TrackerSummon,
}

impl TemplateKind {
    pub fn title(self) -> &'static str {
        match self {
            TemplateKind::TelegramResponder => tr("Telegram Responder"),
            TemplateKind::TrackerSummon => tr("Tracker Summon"),
        }
    }

    pub fn subtitle(self) -> &'static str {
        match self {
            TemplateKind::TelegramResponder => {
                tr("Draft replies to Telegram mentions or direct messages with your approval")
            }
            TemplateKind::TrackerSummon => {
                tr("Analyze Yandex Tracker summons and draft a comment with your approval")
            }
        }
    }

    fn base_id(self) -> &'static str {
        match self {
            TemplateKind::TelegramResponder => "telegram-responder",
            TemplateKind::TrackerSummon => "tracker-summon",
        }
    }
}

/// Generates a unique safe [`FlowId`] derived from `base` without colliding with `existing`.
pub(crate) fn unique_flow_id(base: &str, existing: &[FlowId]) -> FlowId {
    if !existing.iter().any(|id| id.as_str() == base) {
        return FlowId::from(base);
    }
    let mut n = 2usize;
    loop {
        let candidate = format!("{base}-{n}");
        if !existing.iter().any(|id| id.as_str() == candidate) {
            return FlowId::new(candidate);
        }
        n += 1;
    }
}

/// Builds default priority-ordered agent candidates for a new template flow.
pub(crate) fn default_candidates(agent_ids: &[String]) -> Vec<AgentCandidate> {
    if agent_ids.is_empty() {
        return vec![
            AgentCandidate {
                agent_id: "claude".into(),
                reserve_5h_pct: 25,
                reserve_7d_pct: None,
            },
            AgentCandidate {
                agent_id: "gemini".into(),
                reserve_5h_pct: 20,
                reserve_7d_pct: None,
            },
        ];
    }
    agent_ids
        .iter()
        .enumerate()
        .map(|(index, id)| AgentCandidate {
            agent_id: id.clone(),
            reserve_5h_pct: if index == 0 { 25 } else { 20 },
            reserve_7d_pct: None,
        })
        .collect()
}

/// Constructs a complete, validated template [`Flow`].
pub(crate) fn create_template_flow(
    kind: TemplateKind,
    existing_ids: &[FlowId],
    default_project: Option<PathBuf>,
    agent_ids: &[String],
) -> Flow {
    let id = unique_flow_id(kind.base_id(), existing_ids);
    let candidates = default_candidates(agent_ids);
    match kind {
        TemplateKind::TelegramResponder => build_telegram_responder(id, candidates),
        TemplateKind::TrackerSummon => build_tracker_summon(id, default_project, candidates),
    }
}

/// Constructs an empty disabled [`Flow`] so the user can assemble a workflow from scratch.
pub(crate) fn create_blank_flow(existing_ids: &[FlowId], default_project: Option<PathBuf>) -> Flow {
    let id = unique_flow_id("workflow", existing_ids);
    let scope = match default_project {
        Some(path) => {
            let project_id = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| "project".into());
            FlowScope::Project { project_id, path }
        }
        None => FlowScope::Global,
    };
    Flow {
        private: false,
        private_targets: Vec::new(),
        schema_version: FLOW_SCHEMA_VERSION,
        id,
        name: tr("New workflow").to_string(),
        description: String::new(),
        enabled: false,
        full_autonomy_confirmed: false,
        full_autonomy_hash: None,
        scope,
        nodes: Vec::new(),
        edges: Vec::new(),
        zones: Vec::new(),
        metadata: HashMap::new(),
        extra: BTreeMap::new(),
    }
}

fn build_telegram_responder(id: FlowId, candidates: Vec<AgentCandidate>) -> Flow {
    let name = tr("Telegram Responder").to_string();
    let description =
        tr("Reads an incoming Telegram message and drafts a concise reply for approval.")
            .to_string();
    Flow {
        private: false,
        private_targets: Vec::new(),
        schema_version: FLOW_SCHEMA_VERSION,
        id,
        name,
        description,
        enabled: false,
        full_autonomy_confirmed: false,
        full_autonomy_hash: None,
        scope: FlowScope::Global,
        nodes: vec![
            Node {
                id: NodeId::from("trigger"),
                title: tr("Telegram Trigger").to_string(),
                description: tr("Fires when someone mentions you or writes a message").to_string(),
                position: LayoutPoint { x: 40.0, y: 108.0 },
                kind: NodeKind::Trigger(TriggerConfig {
                    plugin_id: "flux.fluxgram".into(),
                    trigger_id: "mention".into(),
                    settings: json!({}),
                    filter_self: true,
                    stale_after_secs: DEFAULT_STALE_AFTER_SECS,
                    coalesce_key_path: Some("chat".into()),
                    pause_policy: PausePolicy::WaitUntilStaleThenDigest {
                        max_wait_secs: DEFAULT_STALE_AFTER_SECS,
                    },
                    output_port: "out".into(),
                }),
            },
            Node {
                id: NodeId::from("guard"),
                title: tr("Anti-loop & Quiet Hours").to_string(),
                description: tr("Limits reply frequency and pauses during quiet hours").to_string(),
                position: LayoutPoint { x: 344.0, y: 108.0 },
                kind: NodeKind::Guard(GuardConfig {
                    allow_targets: Vec::new(),
                    deny_targets: Vec::new(),
                    cooldown_secs: 60,
                    max_streak: 3,
                    quiet_hours: None,
                    condition: None,
                }),
            },
            Node {
                id: NodeId::from("quota"),
                title: tr("Limits and country").to_string(),
                description: tr("Picks an available agent while keeping quota in reserve")
                    .to_string(),
                position: LayoutPoint { x: 648.0, y: 82.0 },
                kind: NodeKind::QuotaRouter(QuotaRouterConfig {
                    agents: candidates,
                    work_kind: WorkKind::Chat,
                    requires_worktree: false,
                    keep_awake: false,
                    pause_policy: None,
                    ok_port: "ok".into(),
                    routes: Vec::new(),
                }),
            },
            Node {
                id: NodeId::from("agent"),
                title: tr("Draft Reply").to_string(),
                description: tr("Reads the message and composes a helpful draft reply").to_string(),
                position: LayoutPoint { x: 968.0, y: 92.0 },
                kind: NodeKind::Agent(AgentNodeConfig {
                    agent: AgentSelection::FromRouter,
                    sandbox: SandboxProfile::ReadOnly,
                    allow_git_push: false,
                    protected_branches: vec![
                        "main".into(),
                        "master".into(),
                        "pre-release".into(),
                    ],
                    project_override: None,
                    prompt: "You received a Telegram message in chat \"{{trigger.chat_title}}\" from {{trigger.sender}}:\n\n{{trigger.text}}\n\nDraft a concise, polite reply in the same language. Output only the reply text without extra commentary.".into(),
                    max_turns: 4,
                    timeout_secs: 120,
                    model: None,
                    effort: None,
                    reuse_session: true,
                    default_port: "done".into(),
                    branches: Vec::new(),
                }),
            },
            Node {
                id: NodeId::from("approval"),
                title: tr("Approve Reply").to_string(),
                description: tr("Wait for confirmation in Flux or remote bot before sending")
                    .to_string(),
                position: LayoutPoint { x: 1272.0, y: 108.0 },
                kind: NodeKind::Approval(ApprovalConfig {
                    mode: ApprovalMode::RequireApproval,
                    title_template: tr("Reply in {{trigger.chat_title}}").into(),
                    channel_template: "FluxGram · {{trigger.chat_title}}".into(),
                    target_template: "{{trigger.chat}}".into(),
                    body_template: "{{last.text}}".into(),
                    allow_edit: true,
                }),
            },
            Node {
                id: NodeId::from("send"),
                title: tr("Send Telegram Message").to_string(),
                description: tr("Delivers the approved reply back to the originating chat")
                    .to_string(),
                position: LayoutPoint { x: 1576.0, y: 118.0 },
                kind: NodeKind::PluginAction(PluginActionConfig {
                    plugin_id: "flux.fluxgram".into(),
                    tool_name: "send_message".into(),
                    arguments_template: json!({
                        "chat": "{{trigger.chat}}",
                        "text": "{{approved.text}}",
                        "reply_to": "{{trigger.message_id}}"
                    }),
                    write: true,
                    approval: ApprovalMode::RequireApproval,
                    target_template: Some("{{trigger.chat}}".into()),
                    target_arg_field: Some("chat".into()),
                    channel_template: Some("FluxGram · {{trigger.chat_title}}".into()),
                    draft_field: Some("text".into()),
                    output_port: "done".into(),
                }),
            },
        ],
        edges: vec![
            edge("e1", "trigger", "out", "guard"),
            edge("e2", "guard", "pass", "quota"),
            edge("e3", "quota", "ok", "agent"),
            edge("e4", "agent", "done", "approval"),
            edge("e5", "approval", "approved", "send"),
        ],
        zones: vec![
            Zone {
                id: "z-input".into(),
                title: tr("Triggers & Limits").to_string(),
                tone: ZoneTone::Input,
                x: 18.0,
                y: 40.0,
                width: 908.0,
                height: 312.0,
            },
            Zone {
                id: "z-approval".into(),
                title: tr("Approval").to_string(),
                tone: ZoneTone::Approval,
                x: 946.0,
                y: 40.0,
                width: 908.0,
                height: 312.0,
            },
        ],
        metadata: HashMap::from([("template".into(), json!("telegram_responder"))]),
        extra: BTreeMap::new(),
    }
}

fn build_tracker_summon(
    id: FlowId,
    default_project: Option<PathBuf>,
    candidates: Vec<AgentCandidate>,
) -> Flow {
    let name = tr("Tracker Summon").to_string();
    let description = tr(
        "Inspects a Yandex Tracker task when you are summoned and drafts a comment for approval.",
    )
    .to_string();
    let scope = match default_project {
        Some(path) => {
            let project_id = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| "project".into());
            FlowScope::Project { project_id, path }
        }
        None => FlowScope::Global,
    };
    Flow {
        private: false,
        private_targets: Vec::new(),
        schema_version: FLOW_SCHEMA_VERSION,
        id,
        name,
        description,
        enabled: false,
        full_autonomy_confirmed: false,
        full_autonomy_hash: None,
        scope,
        nodes: vec![
            Node {
                id: NodeId::from("trigger"),
                title: tr("Tracker Trigger").to_string(),
                description: tr("Fires when you are summoned or assigned on a task").to_string(),
                position: LayoutPoint { x: 40.0, y: 108.0 },
                kind: NodeKind::Trigger(TriggerConfig {
                    plugin_id: "flux.yandex".into(),
                    trigger_id: "summoned".into(),
                    settings: json!({}),
                    filter_self: true,
                    stale_after_secs: DEFAULT_STALE_AFTER_SECS,
                    coalesce_key_path: Some("key".into()),
                    pause_policy: PausePolicy::QueueAndRun,
                    output_port: "out".into(),
                }),
            },
            Node {
                id: NodeId::from("guard"),
                title: tr("Anti-loop & Quiet Hours").to_string(),
                description: tr("Limits automated replies per task").to_string(),
                position: LayoutPoint { x: 344.0, y: 108.0 },
                kind: NodeKind::Guard(GuardConfig {
                    allow_targets: Vec::new(),
                    deny_targets: Vec::new(),
                    cooldown_secs: 120,
                    max_streak: 2,
                    quiet_hours: None,
                    condition: None,
                }),
            },
            Node {
                id: NodeId::from("quota"),
                title: tr("Limits and country").to_string(),
                description: tr("Picks an available agent while keeping quota in reserve")
                    .to_string(),
                position: LayoutPoint { x: 648.0, y: 82.0 },
                kind: NodeKind::QuotaRouter(QuotaRouterConfig {
                    agents: candidates,
                    work_kind: WorkKind::Chat,
                    requires_worktree: false,
                    keep_awake: false,
                    pause_policy: None,
                    ok_port: "ok".into(),
                    routes: Vec::new(),
                }),
            },
            Node {
                id: NodeId::from("agent"),
                title: tr("Analyze & Draft Comment").to_string(),
                description: tr("Analyzes the task and prepares a comment draft").to_string(),
                position: LayoutPoint { x: 968.0, y: 92.0 },
                kind: NodeKind::Agent(AgentNodeConfig {
                    agent: AgentSelection::FromRouter,
                    sandbox: SandboxProfile::ReadOnly,
                    allow_git_push: false,
                    protected_branches: vec![
                        "main".into(),
                        "master".into(),
                        "pre-release".into(),
                    ],
                    project_override: None,
                    prompt: "You were mentioned on Yandex Tracker task {{trigger.key}}: \"{{trigger.summary}}\" (status: {{trigger.status}}).\nAuthor: {{trigger.author}}\nComment:\n{{trigger.comment_text}}\n\nDraft a clear, concise response comment in Markdown. Output only the comment body.".into(),
                    max_turns: 4,
                    timeout_secs: 180,
                    model: None,
                    effort: None,
                    reuse_session: true,
                    default_port: "done".into(),
                    branches: Vec::new(),
                }),
            },
            Node {
                id: NodeId::from("approval"),
                title: tr("Approve Comment").to_string(),
                description: tr("Wait for confirmation before posting to Yandex Tracker")
                    .to_string(),
                position: LayoutPoint { x: 1272.0, y: 108.0 },
                kind: NodeKind::Approval(ApprovalConfig {
                    mode: ApprovalMode::RequireApproval,
                    title_template: tr("Comment on {{trigger.key}}").into(),
                    channel_template: format!("{} · {{{{trigger.key}}}}", tr("Yandex Tracker")),
                    target_template: "{{trigger.key}}".into(),
                    body_template: "{{last.text}}".into(),
                    allow_edit: true,
                }),
            },
            Node {
                id: NodeId::from("comment"),
                title: tr("Post Tracker Comment").to_string(),
                description: tr("Adds the approved comment to the originating task").to_string(),
                position: LayoutPoint { x: 1576.0, y: 118.0 },
                kind: NodeKind::PluginAction(PluginActionConfig {
                    plugin_id: "flux.yandex".into(),
                    tool_name: "add_comment".into(),
                    arguments_template: json!({
                        "key": "{{trigger.key}}",
                        "text": "{{approved.text}}"
                    }),
                    write: true,
                    approval: ApprovalMode::RequireApproval,
                    target_template: Some("{{trigger.key}}".into()),
                    target_arg_field: Some("key".into()),
                    channel_template: Some(format!(
                        "{} · {{{{trigger.key}}}}",
                        tr("Yandex Tracker")
                    )),
                    draft_field: Some("text".into()),
                    output_port: "done".into(),
                }),
            },
        ],
        edges: vec![
            edge("e1", "trigger", "out", "guard"),
            edge("e2", "guard", "pass", "quota"),
            edge("e3", "quota", "ok", "agent"),
            edge("e4", "agent", "done", "approval"),
            edge("e5", "approval", "approved", "comment"),
        ],
        zones: vec![
            Zone {
                id: "z-input".into(),
                title: tr("Triggers & Limits").to_string(),
                tone: ZoneTone::Input,
                x: 18.0,
                y: 40.0,
                width: 908.0,
                height: 312.0,
            },
            Zone {
                id: "z-approval".into(),
                title: tr("Approval").to_string(),
                tone: ZoneTone::Approval,
                x: 946.0,
                y: 40.0,
                width: 908.0,
                height: 312.0,
            },
        ],
        metadata: HashMap::from([("template".into(), json!("tracker_summon"))]),
        extra: BTreeMap::new(),
    }
}

fn edge(id: &str, from: &str, from_port: &str, to: &str) -> Edge {
    Edge {
        id: EdgeId::from(id),
        from: NodeId::from(from),
        from_port: from_port.into(),
        to: NodeId::from(to),
        to_port: "in".into(),
        label: None,
    }
}

/// Builds a synthetic [`TriggerEvent`] matching the first trigger node of `flow` for "Dry Run"
/// ("Тестовый прогон").
pub(crate) fn synthetic_event_for_flow(
    flow: &Flow,
    sample_text: &str,
    now_unix: u64,
) -> TriggerEvent {
    let trigger = flow.nodes.iter().find_map(|node| match &node.kind {
        NodeKind::Trigger(cfg) => Some(cfg),
        _ => None,
    });
    let plugin_id = trigger.map_or("flux.fluxgram", |t| t.plugin_id.as_str());
    let trigger_id = trigger.map_or("mention", |t| t.trigger_id.as_str());
    let trimmed = sample_text.trim();

    if plugin_id == flux_flow::TIMER_PLUGIN_ID {
        let schedule = trigger
            .map(|c| c.settings.clone())
            .unwrap_or_else(|| json!({}));
        return TriggerEvent {
            scope: Default::default(),
            event_id: format!("dry-run:{now_unix}"),
            plugin_id: plugin_id.into(),
            trigger_id: trigger_id.into(),
            created_at_unix: now_unix,
            source: EventSource::System,
            is_self_echo: false,
            origin_target: Some(flow.id.0.clone()),
            label: tr("Schedule").to_string(),
            payload: json!({
                "fired_at": now_unix,
                "trigger_id": trigger_id,
                "schedule": schedule,
                "text": trimmed,
            }),
            attachments: Vec::new(),
        };
    }

    if plugin_id == "flux.yandex" {
        let comment = if trimmed.is_empty() {
            "@user Could you check the status of this task before the release?"
        } else {
            trimmed
        };
        TriggerEvent {
            scope: Default::default(),
            event_id: format!("dry-run:{now_unix}"),
            plugin_id: plugin_id.into(),
            trigger_id: trigger_id.into(),
            created_at_unix: now_unix,
            source: EventSource::OtherPerson,
            is_self_echo: false,
            origin_target: Some("DEMO-42".into()),
            label: "DEMO-42".into(),
            payload: json!({
                "key": "DEMO-42",
                "summary": "Check release readiness",
                "queue": "DEMO",
                "status": "In Progress",
                "author": "Colleague",
                "comment_id": "dry-1",
                "comment_text": comment,
                "url": "https://tracker.yandex.ru/DEMO-42",
            }),
            attachments: Vec::new(),
        }
    } else {
        let text = if trimmed.is_empty() {
            "Hey, could you confirm whether today's deploy is still on track?"
        } else {
            trimmed
        };
        TriggerEvent {
            scope: Default::default(),
            event_id: format!("dry-run:{now_unix}"),
            plugin_id: plugin_id.into(),
            trigger_id: trigger_id.into(),
            created_at_unix: now_unix,
            source: EventSource::OtherPerson,
            is_self_echo: false,
            origin_target: Some("demo:1001".into()),
            label: "Team Chat".into(),
            payload: json!({
                "chat": "demo:1001",
                "chat_title": "Team Chat",
                "chat_kind": "group",
                "message_id": "dry-1",
                "sender": "Alex",
                "text": text,
                "is_mention": trigger_id == "mention",
                "is_direct": trigger_id == "direct-message",
            }),
            attachments: Vec::new(),
        }
    }
}

/// Lists trigger ID choices for a known plugin ID so the form editor can render clean selector
/// chips instead of raw IDs.
pub(crate) fn trigger_choices_for_plugin(
    plugin_id: &str,
) -> &'static [(&'static str, &'static str)] {
    match plugin_id {
        "flux.fluxgram" => &[
            ("mention", "Mention"),
            ("direct-message", "Direct message"),
            ("new-message", "Any message"),
        ],
        "flux.yandex" => &[
            ("summoned", "Summoned"),
            ("assigned", "Assigned to me"),
            ("board-update", "Board updated"),
        ],
        "flux.timer" => &[("interval", "Interval"), ("cron", "Cron")],
        _ => &[],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn templates_are_valid_safe_and_round_trip_json() {
        for kind in [TemplateKind::TelegramResponder, TemplateKind::TrackerSummon] {
            let agents = ["claude".into(), "gemini".into(), "chatgpt".into()];
            let flow = create_template_flow(kind, &[], None, &agents);
            assert!(flow.nodes.iter().any(|node| matches!(
                &node.kind, NodeKind::QuotaRouter(cfg) if cfg.agents == default_candidates(&agents)
            )));
            assert!(flow.validate().is_ok(), "{kind:?} must validate cleanly");
            assert!(!flow.enabled, "new templates start disabled");
            assert!(!flow.full_autonomy_confirmed);
            let json = serde_json::to_string(&flow).unwrap();
            let back: Flow = serde_json::from_str(&json).unwrap();
            assert_eq!(flow, back);

            let has_read_only_agent = flow.nodes.iter().any(|n| {
                matches!(
                    &n.kind,
                    NodeKind::Agent(cfg) if cfg.sandbox == SandboxProfile::ReadOnly
                )
            });
            assert!(has_read_only_agent);

            let has_approval_gate = flow.nodes.iter().any(|n| {
                matches!(
                    &n.kind,
                    NodeKind::Approval(cfg) if cfg.mode == ApprovalMode::RequireApproval
                )
            });
            assert!(has_approval_gate);

            let event = synthetic_event_for_flow(&flow, "Test message", 1_700_000_000);
            assert!(event.origin_target.is_some());
            assert_eq!(event.source, EventSource::OtherPerson);
        }
    }

    #[test]
    fn unique_flow_id_increments_cleanly() {
        let existing = vec![
            FlowId::from("telegram-responder"),
            FlowId::from("telegram-responder-2"),
        ];
        assert_eq!(
            unique_flow_id("telegram-responder", &existing),
            FlowId::from("telegram-responder-3")
        );
    }
}
