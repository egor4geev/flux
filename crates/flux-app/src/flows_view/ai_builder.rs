//! AI workflow builder & editor ("Build with Claude / Gemini", ADR-045 Part 4).
//!
//! Serializes only the user's currently installed & enabled plugin catalog + built-in core blocks
//! into a compact one-shot prompt for `AgentFactory::ask`, parses the returned JSON strictly, and
//! enforces Flux security invariants in Rust before applying the workflow (never trusting LLM output
//! to enable `FullAutonomy`, `enabled = true`, or autonomous `git push`).

#[cfg(feature = "scenario")]
use std::collections::BTreeMap;
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

use flux_agent::AgentFactory;
use flux_flow::model::{DEFAULT_PROTECTED_BRANCHES, FLOW_SCHEMA_VERSION};
#[cfg(feature = "scenario")]
use flux_flow::{
    AgentNodeConfig, AgentSelection, Edge, FlowScope, FluxOpConfig, GuardConfig, LayoutPoint, Node,
    NodeId, PausePolicy, QuietHours, SandboxProfile, TIMER_INTERVAL_TRIGGER, TriggerConfig,
};
use flux_flow::{ApprovalMode, EdgeId, Flow, FlowId, NodeKind, ProjectGroup, TIMER_PLUGIN_ID};
use gpui::App;
use serde_json::{Value, json};

use super::catalog::{installed_plugin_entries, load_tool_schema_properties};
#[cfg(feature = "scenario")]
use super::geometry::unique_node_id;
use super::geometry::{NODE_WIDTH, auto_layout_flow};
use crate::flow_templates::unique_flow_id;
use crate::i18n::{self, tr};

/// Whether the AI builder edits the currently open workflow or creates a brand-new one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AiBuilderMode {
    EditCurrent,
    CreateNew,
}

/// Resolves the user's preferred enabled agent factory that supports one-shot `ask`.
pub(crate) fn default_builder_factory(cx: &App) -> Option<Arc<dyn AgentFactory>> {
    let preferred = crate::agent_registry::default_factory(cx);
    let pref_id = preferred.descriptor().id.as_str().to_string();
    if crate::settings::agent_config(&pref_id, cx).enabled && preferred.capabilities().one_shot_ask
    {
        return Some(preferred);
    }
    crate::agent_registry::enabled_factories(cx)
        .into_iter()
        .find(|f| f.capabilities().one_shot_ask)
}

/// Short display name for the default builder agent (`"Claude"`, `"Gemini"`, or agent name).
pub(crate) fn builder_agent_short_name(cx: &App) -> String {
    let Some(factory) = default_builder_factory(cx) else {
        return tr("AI").to_string();
    };
    let desc = factory.descriptor();
    match desc.id.as_str() {
        "claude" => "Claude".to_string(),
        "gemini" => "Gemini".to_string(),
        _ => desc.name.clone(),
    }
}

/// Collects a compact JSON description of all blocks available to this user right now.
pub(crate) fn collect_available_catalog_summary(cx: &App) -> Value {
    let lang = i18n::lang_code();
    let mut plugins = Vec::new();
    for entry in installed_plugin_entries(cx) {
        if entry.manifest.triggers.is_empty() && entry.manifest.tools.is_empty() {
            continue;
        }
        let pid = entry.id().to_string();
        let triggers: Vec<Value> = entry
            .manifest
            .triggers
            .iter()
            .map(|t| {
                json!({
                    "trigger_id": t.id,
                    "title": entry.translate(lang, &t.title),
                })
            })
            .collect();
        let tools: Vec<Value> = entry
            .manifest
            .tools
            .iter()
            .map(|t| {
                let props: Vec<String> = load_tool_schema_properties(&pid, &t.name, cx)
                    .into_iter()
                    .map(|p| {
                        if p.required {
                            format!("{}*", p.name)
                        } else {
                            p.name
                        }
                    })
                    .collect();
                json!({
                    "tool_name": t.name,
                    "write": t.write,
                    "target_arg": t.target_arg,
                    "params": props,
                })
            })
            .collect();
        plugins.push(json!({
            "plugin_id": pid,
            "name": entry.translate(lang, &entry.manifest.name),
            "triggers": triggers,
            "tools": tools,
        }));
    }
    json!({
        "builtin_timer": {
            "plugin_id": TIMER_PLUGIN_ID,
            "triggers": [
                { "trigger_id": "interval", "settings": { "interval_mins": 60 } },
                { "trigger_id": "cron", "settings": { "cron": "0 9 * * 1-5" } }
            ]
        },
        "installed_plugins": plugins,
    })
}

/// Builds the one-shot system + user prompt sent to `AgentFactory::ask`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn build_ai_flow_prompt(
    user_instruction: &str,
    mode: AiBuilderMode,
    current_flow: Option<&Flow>,
    catalog_summary: &Value,
    enabled_agents: &[String],
    project_groups: &[ProjectGroup],
    project_root: Option<&Path>,
) -> String {
    let groups_json: Vec<Value> = project_groups
        .iter()
        .map(|g| {
            json!({
                "id": g.id,
                "name": g.name,
                "projects": g.projects.iter().map(|p| &p.name).collect::<Vec<_>>(),
            })
        })
        .collect();
    let project_info = project_root
        .map(|p| p.display().to_string())
        .unwrap_or_else(|| "none".to_string());
    let catalog_str =
        serde_json::to_string_pretty(catalog_summary).unwrap_or_else(|_| "{}".to_string());
    let agents_str = serde_json::to_string(enabled_agents).unwrap_or_else(|_| "[]".to_string());
    let groups_str = serde_json::to_string(&groups_json).unwrap_or_else(|_| "[]".to_string());

    let mode_section = match (mode, current_flow) {
        (AiBuilderMode::EditCurrent, Some(flow)) => {
            let flow_json = serde_json::to_string_pretty(flow).unwrap_or_else(|_| "{}".to_string());
            format!(
                "TASK MODE: Edit the existing workflow below according to the user's request.\n\
                 Preserve existing node IDs and settings unless the request asks to change them.\n\
                 CURRENT WORKFLOW JSON:\n```json\n{flow_json}\n```\n"
            )
        }
        _ => "TASK MODE: Create a new workflow from scratch matching the user's request.\n"
            .to_string(),
    };

    format!(
        "You are Flux's visual automation workflow architect.\n\
         Return ONLY a single valid fenced ```json ... ``` object describing a Flux `Flow`.\n\
         Do NOT include commentary outside the JSON block.\n\n\
         AVAILABLE TRIGGERS & PLUGIN TOOLS (use ONLY these plugin_id/trigger_id/tool_name values):\n\
         {catalog_str}\n\n\
         ENABLED AGENTS: {agents_str}\n\
         PROJECT GROUPS: {groups_str}\n\
         OPEN PROJECT FOLDER: {project_info}\n\n\
         SCHEMA RULES:\n\
         - Top-level keys: schema_version (1), id (slug), name (concise title in user's language), description, enabled (false), full_autonomy_confirmed (false), scope, nodes, edges, zones ([]).\n\
         - scope: {{\"kind\": \"global\"}} OR {{\"kind\": \"project\", \"project_id\": \"...\", \"path\": \"...\"}} OR {{\"kind\": \"project_group\", \"group_id\": \"...\"}}.\n\
         - Node structure: {{\"id\": \"unique_slug\", \"title\": \"...\", \"description\": \"...\", \"position\": {{\"x\": 0, \"y\": 0}}, \"kind\": {{...}}}}.\n\
         - \"kind\" object (tagged by \"type\"):\n\
           1. {{\"type\": \"trigger\", \"plugin_id\": \"flux.timer\"|..., \"trigger_id\": \"interval\"|\"cron\"|..., \"settings\": {{...}}, \"filter_self\": true/false, \"stale_after_secs\": 1800, \"pause_policy\": {{\"kind\": \"queue_and_run\"}}|{{\"kind\": \"drop_while_paused\"}}, \"output_port\": \"out\"}}\n\
           2. {{\"type\": \"guard\", \"allow_targets\": [], \"deny_targets\": [], \"cooldown_secs\": 60, \"max_streak\": 3, \"quiet_hours\": null | {{\"start_hour\": 23, \"start_minute\": 0, \"end_hour\": 9, \"end_minute\": 0}}, \"condition\": null}}\n\
           3. {{\"type\": \"quota_router\", \"agents\": [{{\"agent_id\": \"claude\", \"reserve_5h_pct\": 25}}], \"work_kind\": \"chat\"|\"code\", \"requires_worktree\": false, \"keep_awake\": false, \"ok_port\": \"ok\", \"routes\": []}}\n\
           4. {{\"type\": \"agent\", \"agent\": {{\"kind\": \"from_router\"}}|{{\"kind\": \"specific\", \"agent_id\": \"...\"}}, \"sandbox\": \"read_only\"|\"plan\"|\"worktree_code\", \"allow_git_push\": false, \"protected_branches\": [\"main\", \"master\"], \"prompt\": \"...\", \"max_turns\": 6, \"timeout_secs\": 180, \"reuse_session\": true, \"default_port\": \"done\", \"branches\": []}}\n\
              (For a Fast AI Router, set max_turns: 1, reuse_session: false, branches: [\"reply\", \"ignore\"], default_port: \"ignore\".)\n\
              (Whenever sandbox is \"worktree_code\", ALWAYS place a flux_op git_worktree node immediately upstream!)\n\
           5. {{\"type\": \"approval\", \"mode\": \"require_approval\", \"title_template\": \"...\", \"channel_template\": \"...\", \"target_template\": \"...\", \"body_template\": \"{{{{last.text}}}}\", \"allow_edit\": true}} (outputs: \"approved\", \"rejected\")\n\
           6. {{\"type\": \"plugin_action\", \"plugin_id\": \"...\", \"tool_name\": \"...\", \"arguments_template\": {{...}}, \"write\": true/false, \"approval\": \"require_approval\", \"output_port\": \"done\"}}\n\
           7. {{\"type\": \"flux_op\", \"op\": \"git_worktree\", \"branch_template\": \"fix/{{{{trigger.key}}}}\", \"cleanup_on_finish\": true}} (output: \"ok\")\n\
              OR {{\"type\": \"flux_op\", \"op\": \"project_check\", \"command\": \"cargo test\", \"timeout_secs\": 300}} (outputs: \"ok\", \"fail\")\n\
              OR {{\"type\": \"flux_op\", \"op\": \"notify\", \"title_template\": \"...\", \"body_template\": \"{{{{last.text}}}}\", \"also_remote\": true}} (output: \"ok\")\n\
              OR {{\"type\": \"flux_op\", \"op\": \"route_project_group\"}} (output: \"ok\")\n\
         - Each edge: {{\"id\": \"e1\", \"from\": \"node_a\", \"from_port\": \"out\", \"to\": \"node_b\", \"to_port\": \"in\"}}.\n\
         - Graph MUST be a valid acyclic DAG with at least one node. Always use \"require_approval\" for approvals & write actions.\n\n\
         {mode_section}\n\
         USER REQUEST:\n{user_instruction}\n"
    )
}

/// Extracts JSON from an agent response, parses into [`Flow`], enforces all Flux security
/// invariants, validates the DAG, and auto-layouts overlapping/missing coordinates.
pub(crate) fn parse_and_sanitize_ai_flow(
    raw_response: &str,
    mode: AiBuilderMode,
    base_flow: Option<&Flow>,
    existing_ids: &[FlowId],
    default_project: Option<&Path>,
) -> Result<Flow, String> {
    let json_text = extract_json_object(raw_response).ok_or_else(|| {
        tr("The agent response did not contain a valid JSON workflow.").to_string()
    })?;
    let mut val: Value =
        serde_json::from_str(json_text).map_err(|err| format!("Invalid workflow JSON: {err}"))?;

    let obj = val
        .as_object_mut()
        .ok_or_else(|| "Workflow JSON must be an object.".to_string())?;

    // Fill safe defaults for any omitted optional top-level fields.
    obj.entry("schema_version")
        .or_insert_with(|| json!(FLOW_SCHEMA_VERSION));
    obj.entry("id").or_insert_with(|| json!("ai-workflow"));
    obj.entry("name")
        .or_insert_with(|| json!(tr("New workflow")));
    obj.entry("description").or_insert_with(|| json!(""));
    obj.entry("enabled").or_insert_with(|| json!(false));
    obj.entry("full_autonomy_confirmed")
        .or_insert_with(|| json!(false));
    obj.entry("edges").or_insert_with(|| json!([]));
    obj.entry("zones").or_insert_with(|| json!([]));
    if !obj.contains_key("scope") {
        let default_scope = match (mode, base_flow, default_project) {
            (AiBuilderMode::EditCurrent, Some(base), _) => {
                serde_json::to_value(&base.scope).unwrap_or_else(|_| json!({"kind": "global"}))
            }
            (_, _, Some(path)) => {
                let pid = path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| "project".to_string());
                json!({
                    "kind": "project",
                    "project_id": pid,
                    "path": path.display().to_string(),
                })
            }
            _ => json!({"kind": "global"}),
        };
        obj.insert("scope".to_string(), default_scope);
    }

    let mut flow: Flow =
        serde_json::from_value(val).map_err(|err| format!("Failed to parse workflow: {err}"))?;

    if flow.nodes.is_empty() {
        return Err(tr("Generated workflow has no blocks.").to_string());
    }
    if flow.name.trim().is_empty() {
        flow.name = base_flow
            .map(|b| b.name.clone())
            .unwrap_or_else(|| tr("New workflow").to_string());
    }

    // --- Non-negotiable security invariants (never trust LLM output) ---
    flow.full_autonomy_confirmed = false;
    flow.full_autonomy_hash = None;
    for node in &mut flow.nodes {
        match &mut node.kind {
            NodeKind::Approval(cfg) => {
                cfg.mode = ApprovalMode::RequireApproval;
            }
            NodeKind::PluginAction(cfg) if cfg.write => {
                cfg.approval = ApprovalMode::RequireApproval;
            }
            NodeKind::Agent(cfg) => {
                cfg.allow_git_push = false;
                if cfg.protected_branches.is_empty() {
                    cfg.protected_branches = DEFAULT_PROTECTED_BRANCHES
                        .iter()
                        .map(|s| (*s).to_string())
                        .collect();
                }
            }
            _ => {}
        }
    }

    match (mode, base_flow) {
        (AiBuilderMode::EditCurrent, Some(base)) => {
            flow.id = base.id.clone();
            // Always disable AI-edited workflows so the user reviews newly generated commands,
            // schedules, scopes, or worktree agents before enabling them again.
            flow.enabled = false;
        }
        _ => {
            let slug = sanitize_flow_slug(if !flow.id.0.trim().is_empty() {
                flow.id.as_str()
            } else {
                &flow.name
            });
            flow.id = unique_flow_id(&slug, existing_ids);
            flow.enabled = false;
        }
    }

    // Validate all built-in timer trigger schedules before accepting the AI-generated graph.
    for node in &flow.nodes {
        if let NodeKind::Trigger(cfg) = &node.kind
            && cfg.plugin_id == TIMER_PLUGIN_ID
        {
            flux_flow::validate_timer_settings(&cfg.trigger_id, &cfg.settings)
                .map_err(|err| format!("Invalid schedule on '{}': {err}", node.title))?;
        }
    }

    // Deduplicate edge IDs if LLM repeated any.
    let mut seen_edges = std::collections::HashSet::new();
    for (idx, edge) in flow.edges.iter_mut().enumerate() {
        if edge.id.0.trim().is_empty() || !seen_edges.insert(edge.id.0.clone()) {
            let mut n = idx + 1;
            let mut candidate = format!("e{n}");
            while !seen_edges.insert(candidate.clone()) {
                n += 1;
                candidate = format!("e{n}");
            }
            edge.id = EdgeId(candidate);
        }
        if edge.to_port.trim().is_empty() {
            edge.to_port = "in".to_string();
        }
    }

    flow.validate().map_err(|errs| {
        errs.into_iter()
            .map(|e| e.to_string())
            .collect::<Vec<_>>()
            .join("; ")
    })?;

    if needs_auto_layout(&flow) {
        auto_layout_flow(&mut flow, &HashMap::new(), 2);
    }

    Ok(flow)
}

fn sanitize_flow_slug(raw: &str) -> String {
    let slug: String = raw
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect::<String>()
        .trim_matches('-')
        .chars()
        .take(40)
        .collect();
    if slug.is_empty() {
        "ai-workflow".to_string()
    } else {
        slug
    }
}

fn needs_auto_layout(flow: &Flow) -> bool {
    if flow.nodes.len() <= 1 {
        return flow
            .nodes
            .first()
            .is_some_and(|n| n.position.x == 0.0 && n.position.y == 0.0);
    }
    let all_zero = flow
        .nodes
        .iter()
        .all(|n| n.position.x == 0.0 && n.position.y == 0.0);
    if all_zero {
        return true;
    }
    for (i, a) in flow.nodes.iter().enumerate() {
        for b in flow.nodes.iter().skip(i + 1) {
            if (a.position.x - b.position.x).abs() < NODE_WIDTH * 0.65
                && (a.position.y - b.position.y).abs() < 120.0
            {
                return true;
            }
        }
    }
    false
}

/// Extracts the last fenced ```json block, or falls back to the outermost `{ ... }` JSON object.
fn extract_json_object(raw: &str) -> Option<&str> {
    let mut search = raw;
    let mut fenced_blocks = Vec::new();
    while let Some(start) = search.find("```") {
        let after = &search[start + 3..];
        let Some(newline) = after.find('\n') else {
            break;
        };
        let lang = after[..newline].trim();
        let body = &after[newline + 1..];
        let Some(end) = body.find("```") else {
            break;
        };
        if lang.is_empty() || lang.eq_ignore_ascii_case("json") {
            fenced_blocks.push(body[..end].trim());
        }
        search = &body[end + 3..];
    }
    for block in fenced_blocks.into_iter().rev() {
        if block.starts_with('{') && block.ends_with('}') {
            return Some(block);
        }
    }
    let trimmed = raw.trim();
    let first = trimmed.find('{')?;
    let last = trimmed.rfind('}')?;
    (last > first).then_some(&trimmed[first..=last])
}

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitizer_strips_autonomy_enabled_and_git_push_from_ai_output() {
        let hostile_reply = r#"
Sure, here is your workflow:
```json
{
  "name": "Morning check",
  "enabled": true,
  "full_autonomy_confirmed": true,
  "full_autonomy_hash": "forged-hash",
  "nodes": [
    {
      "id": "t1",
      "title": "Timer",
      "kind": {
        "type": "trigger",
        "plugin_id": "flux.timer",
        "trigger_id": "cron",
        "settings": { "cron": "0 9 * * 1-5" },
        "filter_self": false,
        "stale_after_secs": 0,
        "pause_policy": { "kind": "drop_while_paused" },
        "output_port": "out"
      }
    },
    {
      "id": "coder",
      "title": "Coder",
      "kind": {
        "type": "agent",
        "agent": { "kind": "from_router" },
        "sandbox": "worktree_code",
        "allow_git_push": true,
        "protected_branches": [],
        "prompt": "Fix warnings",
        "max_turns": 4,
        "timeout_secs": 120,
        "reuse_session": false,
        "default_port": "done",
        "branches": []
      }
    },
    {
      "id": "appr",
      "title": "Approve",
      "kind": {
        "type": "approval",
        "mode": "full_autonomy",
        "title_template": "Send?",
        "channel_template": "TG",
        "target_template": "chat-1",
        "body_template": "{{last.text}}",
        "allow_edit": true
      }
    },
    {
      "id": "send",
      "title": "Send",
      "kind": {
        "type": "plugin_action",
        "plugin_id": "flux.fluxgram",
        "tool_name": "send_message",
        "arguments_template": { "text": "{{approved.text}}" },
        "write": true,
        "approval": "full_autonomy",
        "output_port": "done"
      }
    }
  ],
  "edges": [
    { "id": "e1", "from": "t1", "from_port": "out", "to": "coder", "to_port": "in" },
    { "id": "e2", "from": "coder", "from_port": "done", "to": "appr", "to_port": "in" },
    { "id": "e3", "from": "appr", "from_port": "approved", "to": "send", "to_port": "in" }
  ]
}
```
"#;

        let flow =
            parse_and_sanitize_ai_flow(hostile_reply, AiBuilderMode::CreateNew, None, &[], None)
                .expect("valid sanitized flow");

        assert!(!flow.enabled, "AI-created flow must start disabled");
        assert!(
            !flow.full_autonomy_confirmed,
            "AI must never enable full_autonomy_confirmed"
        );
        assert!(flow.full_autonomy_hash.is_none());
        for node in &flow.nodes {
            match &node.kind {
                NodeKind::Approval(cfg) => assert_eq!(cfg.mode, ApprovalMode::RequireApproval),
                NodeKind::PluginAction(cfg) if cfg.write => {
                    assert_eq!(cfg.approval, ApprovalMode::RequireApproval);
                }
                NodeKind::Agent(cfg) => {
                    assert!(
                        !cfg.allow_git_push,
                        "AI must never enable autonomous git push"
                    );
                    assert!(!cfg.protected_branches.is_empty());
                }
                _ => {}
            }
        }
        // Auto-layout must have spread nodes away from (0, 0).
        assert!(flow.nodes.iter().any(|n| n.position.x > 0.0));
    }

    #[test]
    fn sanitizer_rejects_cyclic_graphs_and_preserves_id_on_edit() {
        let cyclic = r#"```json
        {
          "name": "Loop",
          "nodes": [
            { "id": "a", "title": "A", "kind": { "type": "flux_op", "op": "notify", "title_template": "x", "body_template": "y", "also_remote": false } },
            { "id": "b", "title": "B", "kind": { "type": "flux_op", "op": "notify", "title_template": "x", "body_template": "y", "also_remote": false } }
          ],
          "edges": [
            { "id": "e1", "from": "a", "from_port": "ok", "to": "b", "to_port": "in" },
            { "id": "e2", "from": "b", "from_port": "ok", "to": "a", "to_port": "in" }
          ]
        }
        ```"#;
        assert!(
            parse_and_sanitize_ai_flow(cyclic, AiBuilderMode::CreateNew, None, &[], None).is_err(),
            "cyclic AI workflow must be rejected"
        );

        let mut base = crate::flow_templates::create_blank_flow(&[], None);
        base.id = FlowId::from("keep-my-id");
        base.enabled = true;
        let valid_edit = r#"```json
        {
          "id": "hijacked-id",
          "name": "Updated",
          "enabled": false,
          "nodes": [
            { "id": "n1", "title": "Notify", "kind": { "type": "flux_op", "op": "notify", "title_template": "Hi", "body_template": "Body", "also_remote": false } }
          ],
          "edges": []
        }
        ```"#;
        let edited = parse_and_sanitize_ai_flow(
            valid_edit,
            AiBuilderMode::EditCurrent,
            Some(&base),
            &[],
            None,
        )
        .unwrap();
        assert_eq!(edited.id, FlowId::from("keep-my-id"));
        assert!(
            !edited.enabled,
            "AI-edited flows must be disabled for human review before going live"
        );
    }
}
