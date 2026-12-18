#[cfg(feature = "scenario")]
use std::collections::BTreeMap;
use std::collections::HashMap;
use std::path::Path;

use flux_flow::model::{DEFAULT_PROTECTED_BRANCHES, FLOW_SCHEMA_VERSION};
use flux_flow::{
    AgentNodeConfig, AgentSelection, EdgeId, Flow, FlowId, NodeId, NodeKind, TIMER_PLUGIN_ID,
};
#[cfg(feature = "scenario")]
use flux_flow::{
    Edge, FlowScope, FluxOpConfig, GuardConfig, LayoutPoint, Node, PausePolicy, QuietHours,
    SandboxProfile, TIMER_INTERVAL_TRIGGER, TriggerConfig,
};
use serde_json::json;

use crate::flows::model::ai_builder::AiBuilderMode;
use crate::flows::model::geometry::auto_layout_flow;
#[cfg(feature = "scenario")]
use crate::flows::model::geometry::unique_node_id;
use crate::flows::templates::unique_flow_id;
use crate::i18n::tr;

/// Deterministic offline builder for headless UI scenarios (`FLUX_FLOW_FAKE_AGENT=1`).
#[cfg(feature = "scenario")]
pub(crate) fn fake_ai_build_flow(
    instruction: &str,
    mode: AiBuilderMode,
    base_flow: Option<&Flow>,
    existing_ids: &[FlowId],
    default_project: Option<&Path>,
) -> Flow {
    if mode == AiBuilderMode::EditCurrent
        && let Some(base) = base_flow
    {
        let mut edited = base.clone();
        let quiet_id = unique_node_id(&edited, "quiet-hours");
        let quiet_node = Node {
            id: quiet_id.clone(),
            title: tr("Quiet Hours").to_string(),
            description: tr(
                "Pauses incoming events during night hours and queues them until morning",
            )
            .to_string(),
            position: LayoutPoint::default(),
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
        };
        if let Some(first_edge) = edited.edges.first_mut() {
            let old_to = first_edge.to.clone();
            first_edge.to = quiet_id.clone();
            let new_eid = EdgeId(format!("e-ai-{}", edited.edges.len() + 1));
            edited.edges.push(Edge {
                id: new_eid,
                from: quiet_id,
                from_port: "pass".into(),
                to: old_to,
                to_port: "in".into(),
                label: None,
            });
        }
        edited.nodes.push(quiet_node);
        edited.full_autonomy_confirmed = false;
        edited.full_autonomy_hash = None;
        auto_layout_flow(&mut edited, &HashMap::new(), 2);
        return edited;
    }

    let id = unique_flow_id("scheduled-check", existing_ids);
    let scope = match default_project {
        Some(path) => {
            let pid = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| "project".to_string());
            FlowScope::Project {
                project_id: pid,
                path: path.to_path_buf(),
            }
        }
        None => FlowScope::Global,
    };
    let name = if instruction.trim().is_empty() {
        tr("Scheduled project check").to_string()
    } else {
        instruction.trim().chars().take(42).collect()
    };
    let mut flow = Flow {
        private: false,
        private_targets: Vec::new(),
        schema_version: FLOW_SCHEMA_VERSION,
        id,
        name,
        description: instruction.trim().to_string(),
        enabled: false,
        full_autonomy_confirmed: false,
        full_autonomy_hash: None,
        scope,
        nodes: vec![
            Node {
                id: NodeId::from("schedule"),
                title: tr("Schedule / Timer").to_string(),
                description: tr("Runs the workflow periodically on an interval or cron schedule")
                    .to_string(),
                position: LayoutPoint::default(),
                kind: NodeKind::Trigger(TriggerConfig {
                    plugin_id: TIMER_PLUGIN_ID.into(),
                    trigger_id: TIMER_INTERVAL_TRIGGER.into(),
                    settings: json!({ "interval_mins": 60 }),
                    filter_self: false,
                    stale_after_secs: 0,
                    coalesce_key_path: None,
                    pause_policy: PausePolicy::DropWhilePaused,
                    output_port: "out".into(),
                }),
            },
            Node {
                id: NodeId::from("worktree"),
                title: tr("Git worktree").to_string(),
                description: tr("Isolates background code tasks without switching your branch")
                    .to_string(),
                position: LayoutPoint::default(),
                kind: NodeKind::FluxOp(FluxOpConfig::GitWorktree {
                    branch_template: "auto/check".into(),
                    cleanup_on_finish: true,
                }),
            },
            Node {
                id: NodeId::from("agent"),
                title: tr("Agent session").to_string(),
                description: tr("Inspects recent issues and prepares fixes inside the worktree")
                    .to_string(),
                position: LayoutPoint::default(),
                kind: NodeKind::Agent(AgentNodeConfig {
                    agent: AgentSelection::FromRouter,
                    sandbox: SandboxProfile::WorktreeCode,
                    allow_git_push: false,
                    protected_branches: DEFAULT_PROTECTED_BRANCHES
                        .iter()
                        .map(|s| (*s).to_string())
                        .collect(),
                    project_override: None,
                    prompt: instruction.trim().to_string(),
                    max_turns: 6,
                    timeout_secs: 180,
                    model: None,
                    effort: None,
                    reuse_session: false,
                    default_port: "done".into(),
                    branches: Vec::new(),
                }),
            },
            Node {
                id: NodeId::from("check"),
                title: tr("Project check").to_string(),
                description: tr("Runs tests or build check command to verify zero new errors")
                    .to_string(),
                position: LayoutPoint::default(),
                kind: NodeKind::FluxOp(FluxOpConfig::ProjectCheck {
                    command: "cargo test".into(),
                    timeout_secs: 300,
                }),
            },
            Node {
                id: NodeId::from("notify"),
                title: tr("Notification / Flux Remote").to_string(),
                description: tr(
                    "Posts an update in Flux and optionally forwards it to Flux Remote",
                )
                .to_string(),
                position: LayoutPoint::default(),
                kind: NodeKind::FluxOp(FluxOpConfig::Notify {
                    title_template: tr("Automation report").to_string(),
                    body_template: "{{last.text}}".into(),
                    also_remote: true,
                }),
            },
        ],
        edges: vec![
            Edge {
                id: EdgeId::from("e1"),
                from: NodeId::from("schedule"),
                from_port: "out".into(),
                to: NodeId::from("worktree"),
                to_port: "in".into(),
                label: None,
            },
            Edge {
                id: EdgeId::from("e2"),
                from: NodeId::from("worktree"),
                from_port: "ok".into(),
                to: NodeId::from("agent"),
                to_port: "in".into(),
                label: None,
            },
            Edge {
                id: EdgeId::from("e3"),
                from: NodeId::from("agent"),
                from_port: "done".into(),
                to: NodeId::from("check"),
                to_port: "in".into(),
                label: None,
            },
            Edge {
                id: EdgeId::from("e4"),
                from: NodeId::from("check"),
                from_port: "fail".into(),
                to: NodeId::from("notify"),
                to_port: "in".into(),
                label: None,
            },
        ],
        zones: Vec::new(),
        metadata: HashMap::new(),
        extra: BTreeMap::new(),
    };
    auto_layout_flow(&mut flow, &HashMap::new(), 2);
    flow
}
