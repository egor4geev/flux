//! AI workflow builder & editor ("Build with Claude / Gemini", ADR-045 Part 4).
//!
//! Serializes only the user's currently installed & enabled plugin catalog + built-in core blocks
//! into the builder chat's system prompt (`flows::view::builder_chat`), parses the proposed JSON strictly, and
//! enforces Flux security invariants in Rust before applying the workflow (never trusting LLM output
//! to enable `FullAutonomy`, `enabled = true`, or autonomous `git push`).

#[cfg(feature = "scenario")]
use std::collections::BTreeMap;
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

use flux_agent::AgentFactory;
use flux_flow::model::{DEFAULT_PROTECTED_BRANCHES, FLOW_SCHEMA_VERSION};
use flux_flow::{
    AgentNodeConfig, AgentSelection, ApprovalMode, EdgeId, Flow, FlowId, NodeId, NodeKind,
    ProjectGroup, TIMER_PLUGIN_ID, Zone, ZoneTone,
};
#[cfg(feature = "scenario")]
use flux_flow::{
    Edge, FlowScope, FluxOpConfig, GuardConfig, LayoutPoint, Node, PausePolicy, QuietHours,
    SandboxProfile, TIMER_INTERVAL_TRIGGER, TriggerConfig,
};
use flux_plugin::automation::AutomationTarget;
use gpui::App;
use serde_json::{Value, json};

use super::catalog::{
    SchemaProperty, SchemaValueKind, installed_plugin_entries, load_tool_schema_properties,
    load_trigger_payload_properties, load_trigger_schema_properties,
};
#[cfg(feature = "scenario")]
use super::geometry::unique_node_id;
use super::geometry::{NODE_WIDTH, auto_layout_flow};
use super::zones::{clean_zone_title, fit_zone_around, node_world_rects, parse_zone_tone};
use crate::flows::models::is_model_class;
use crate::flows::templates::unique_flow_id;
use crate::i18n::{self, tr};

/// Whether the AI builder edits the currently open workflow or creates a brand-new one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AiBuilderMode {
    EditCurrent,
    CreateNew,
}

/// The agent the builder chats with: the user's default agent when enabled, otherwise the first
/// enabled one.
pub(crate) fn default_builder_factory(cx: &App) -> Option<Arc<dyn AgentFactory>> {
    let preferred = crate::base::agent_registry::default_factory(cx);
    let pref_id = preferred.descriptor().id.as_str().to_string();
    if crate::base::settings::agent_config(&pref_id, cx).enabled {
        return Some(preferred);
    }
    crate::base::agent_registry::enabled_factories(cx)
        .into_iter()
        .next()
}

/// Short display name for the default builder agent (`"Claude"`, `"Gemini"`, `"ChatGPT"`, …).
pub(crate) fn builder_agent_short_name(cx: &App) -> String {
    let Some(factory) = default_builder_factory(cx) else {
        return tr("AI").to_string();
    };
    factory.descriptor().name.clone()
}

/// A model an agent offers to Agent blocks: its id, display name and effort ids.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ModelChoice {
    pub id: String,
    pub name: String,
    pub efforts: Vec<String>,
}

/// What one enabled agent offers for an Agent block's `model`/`effort` (its probe cache).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct AgentModelChoices {
    pub agent_id: String,
    pub models: Vec<ModelChoice>,
    /// The agent's effort ids when no model is chosen.
    pub efforts: Vec<String>,
}

/// Effort ids every agent understands: an Agent block fed by a router may get only these.
const ROUTER_EFFORTS: [&str; 3] = ["low", "medium", "high"];

/// The models and efforts of `agent_ids` from the agents' cached probes (Settings → Agents);
/// an agent never probed offers none. The `default` alias is left out: `null` already means the
/// agent's own settings.
pub(crate) fn collect_agent_model_choices(
    agent_ids: &[String],
    cx: &App,
) -> Vec<AgentModelChoices> {
    agent_ids
        .iter()
        .filter_map(|agent_id| {
            let config = crate::base::settings::agent_config(agent_id, cx);
            let state = crate::agents::cached_agent_state(agent_id, config.path.as_deref())?;
            Some(AgentModelChoices {
                agent_id: agent_id.clone(),
                models: state
                    .models
                    .iter()
                    .filter(|m| !m.disabled && m.id != "default")
                    .map(|m| ModelChoice {
                        id: m.id.clone(),
                        name: m.display_name.clone(),
                        efforts: m.efforts.iter().map(|e| e.id.clone()).collect(),
                    })
                    .collect(),
                efforts: state.efforts.iter().map(|e| e.id.clone()).collect(),
            })
        })
        .collect()
}

/// The prompt's section on per-block models and efforts.
fn agent_models_section(agent_models: &[AgentModelChoices]) -> String {
    let listed: Vec<Value> = agent_models
        .iter()
        .filter(|a| !a.models.is_empty() || !a.efforts.is_empty())
        .map(|a| {
            json!({
                "agent_id": a.agent_id,
                "models": a.models.iter().map(|m| json!({
                    "id": m.id,
                    "name": m.name,
                    "efforts": m.efforts,
                })).collect::<Vec<_>>(),
                "efforts_without_model": a.efforts,
            })
        })
        .collect();
    if listed.is_empty() {
        return "AGENT MODELS: unknown — set \"model\": null, \"@fast\" or \"@strong\" and \"effort\": null on agent nodes.\n"
            .to_string();
    }
    let listed = serde_json::to_string(&listed).unwrap_or_else(|_| "[]".to_string());
    format!(
        "AGENT MODELS (per agent node \"model\" and \"effort\"; use ONLY ids listed for that node's agent):\n\
         {listed}\n\
         MODEL RULES:\n\
         - \"model\" may also be a class: \"@fast\" (the running agent's fast model) or \"@strong\" (its strongest everyday model); Flux picks the model when the step starts.\n\
         - Simple replies, classification, routing, summaries → \"@fast\" (or the agent's fast model) + \"low\" effort.\n\
         - Code changes in a worktree (sandbox \"worktree_code\") or deep analysis → \"@strong\" (or the agent's strongest model) + \"high\" effort.\n\
         - Unsure → \"model\": null, \"effort\": null (the user's own agent settings).\n\
         - With \"agent\": {{\"kind\": \"from_router\"}} the agent is unknown in advance: \"model\" only \"@fast\", \"@strong\" or null; \"effort\" only \"low\", \"medium\", \"high\" or null. Never pin a specific agent just to get a strong model — use \"@strong\".\n\
         - An effort must be one the chosen model lists; with \"model\": null or a class, one of efforts_without_model.\n"
    )
}

/// How many of a plugin's targets the builder's catalog lists.
const BUILDER_TARGETS_CAP: usize = 50;

/// A plugin's targets for the builder's catalog (plugin API 0.9): only the ones available to
/// agents — never a private one (a hidden chat) — at most [`BUILDER_TARGETS_CAP`].
fn builder_targets(targets: &[AutomationTarget]) -> Vec<Value> {
    targets
        .iter()
        .filter(|t| t.open && !t.private)
        .take(BUILDER_TARGETS_CAP)
        .map(|t| {
            let mut v = json!({ "id": t.id, "title": t.title });
            if let Some(detail) = &t.detail {
                v["detail"] = json!(detail);
            }
            v
        })
        .collect()
}

/// Collects a compact JSON description of all blocks available to this user right now: each
/// trigger with what its events carry, each plugin tool with its parameters, and the targets
/// (chats) a trigger can be bound to.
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
                let mut trigger = json!({
                    "trigger_id": t.id,
                    "title": entry.translate(lang, &t.title),
                    "description": entry.translate(lang, &t.description),
                });
                let settings = load_trigger_schema_properties(&pid, &t.id, cx);
                if !settings.is_empty() {
                    trigger["settings"] = schema_summary(&settings);
                }
                let payload = load_trigger_payload_properties(&pid, &t.id, cx);
                if !payload.is_empty() {
                    trigger["payload"] = schema_summary(&payload);
                }
                if let Some(field) = &t.target_field {
                    trigger["target_field"] = json!(field);
                }
                trigger
            })
            .collect();
        let tools: Vec<Value> = entry
            .manifest
            .tools
            .iter()
            .map(|t| {
                json!({
                    "tool_name": t.name,
                    "description": entry.translate(lang, &t.description),
                    "write": t.write,
                    "target_arg": t.target_arg,
                    "params": schema_summary(&load_tool_schema_properties(&pid, &t.name, cx)),
                })
            })
            .collect();
        let mut plugin = json!({
            "plugin_id": pid,
            "name": entry.translate(lang, &entry.manifest.name),
            "triggers": triggers,
            "tools": tools,
        });
        if entry
            .manifest
            .triggers
            .iter()
            .any(|t| t.target_field.is_some())
        {
            let offered = crate::flows::service::global(cx)
                .map(|m| m.read(cx).plugin_targets(&pid))
                .unwrap_or_default();
            plugin["targets"] = json!(builder_targets(&offered));
        }
        plugins.push(plugin);
    }
    json!({
        "builtin_timer": {
            "plugin_id": TIMER_PLUGIN_ID,
            "triggers": [
                { "trigger_id": "interval", "settings": { "interval_mins": 60 }, "payload": {} },
                { "trigger_id": "cron", "settings": { "cron": "0 9 * * 1-5" }, "payload": {} }
            ]
        },
        "installed_plugins": plugins,
    })
}

/// Schema fields as `{"name*": "type — description"}` (`*` — required), the way the prompt
/// lists parameters and event fields.
fn schema_summary(props: &[SchemaProperty]) -> Value {
    let fields = props
        .iter()
        .map(|p| {
            let name = if p.required {
                format!("{}*", p.name)
            } else {
                p.name.clone()
            };
            let kind = match p.kind {
                SchemaValueKind::String => "string",
                SchemaValueKind::Integer => "integer",
                SchemaValueKind::Number => "number",
                SchemaValueKind::Boolean => "boolean",
                SchemaValueKind::Json => "json",
            };
            let mut text = kind.to_string();
            if !p.enum_values.is_empty() {
                text.push_str(&format!(" ({})", p.enum_values.join(" | ")));
            }
            if !p.description.is_empty() {
                text.push_str(" — ");
                text.push_str(&p.description);
            }
            (name, Value::String(text))
        })
        .collect::<serde_json::Map<String, Value>>();
    Value::Object(fields)
}

/// How Flux runs a workflow, for the builder: what it would otherwise dig out of Flux's code.
const FLOW_REFERENCE: &str = r#"HOW FLUX RUNS A WORKFLOW — everything you need about Flux is here and in the catalog above. Never read Flux's source code, its settings files or other projects to learn it. Read files only inside the workflow's project folder, and only for its build/test commands or conventions. Use read-only plugin tools for real ids (chats, queues, tasks). Don't save memories.
- Templates "{{path}}" work in prompts, titles, bodies and plugin arguments: dot paths, array indexes as numbers; a missing path renders empty; in plugin arguments a string that is exactly one placeholder keeps its JSON type.
- Variables: trigger.* — the trigger's payload (its fields are the catalog's "payload"; timer triggers have none); event.* — id, plugin_id, trigger_id, source, origin_target (the chat or task the event came from), label, created_at_unix; last.* — the previous block's output; nodes.<node_id>.* — any earlier block's output; router.selected_agent; approved.text (the approved, possibly edited text); worktree.worktree_path, worktree.branch; check.ok, check.stdout, check.stderr; project.project_path.
- Outputs and ports (edges go from these "from_port" values; every input port is "in"):
  trigger — its payload; its output_port ("out").
  guard — {allowed}; "pass", or "skip" when blocked (allow/deny lists match event.origin_target, cooldown, max_streak, condition false); quiet hours pause the run until they end.
  quota_router — {selected_agent, work_kind, route}; ok_port ("ok") or a route's output_port; an optional "pause" branch runs once when the router pauses (e.g. to notify).
  agent — {text, structured, chosen_branch, agent_id, session_id, turns_used}; a port per name in "branches" (the agent picks one), else default_port ("done"). With branches Flux asks the agent to end its reply with ```json {"branch": "..."}```; other fields you ask for in that block land in nodes.<id>.structured (ask for {"branch": "...", "key": "DE-1"}, then use {{nodes.<id>.structured.key}}).
  approval — {text, target, approved_by_human}; "approved" / "rejected"; the approved text becomes last.text.
  plugin_action — {text (the tool's answer), output: {text, summary, detail}, summary}; its output_port ("done").
  flux_op — git_worktree {worktree_path, branch, repo_root} "ok"; project_check {ok, exit_code, stdout, stderr} "ok" / "fail"; notify "ok"; route_project_group {project_path} "ok".
- Trigger "settings": {"filter": {"<payload field>": value | [values]}} runs only matching events; "filter_self": true skips the user's own messages.
- Bound chats: a trigger with a "target_field" runs for every chat available to agents; to bind it to chosen chats set "settings": {"filter": {"<target_field>": ["<id>", ...]}} with ids from its plugin's "targets" only — never invent an id. A plugin action's target argument ("target_arg") takes "{{trigger.<target_field>}}" (the chat the event came from) or one listed id. Ids in the current workflow that "targets" doesn't list (such as "hidden:…") are chats the user picked: keep them exactly as they are, never drop or rewrite them unless the user asks to unbind. For a chat that isn't listed, tell the user to pick it in the block's chat field.
- Guard "condition": {"op": "equals" | "not_equals", "field": "trigger.text", "value": ...} | {"op": "contains", "field": ..., "substring": "..."} | {"op": "in", "field": ..., "values": [...]} | {"op": "exists", "field": ...} | {"op": "all" | "any", "conditions": [...]} | {"op": "not", "condition": {...}}; fields are variable paths.
- Limits and country (quota_router): Flux checks heat, power (code work waits on battery), free disk (worktrees) and concurrency (2 runs, 1 code run), then tries "agents" in order: enabled, signed in, allowed in the user's current country, and above its reserve of the 5-hour limit (and of the 7-day one when reserve_7d_pct is set). The first that passes runs the agent steps after it; if none passes, the run pauses and resumes by itself. Agent steps after a router use {"kind": "from_router"} — a pinned agent ignores the router's choice; pick their strength with "model": "@fast" or "@strong".
- Safety (Flux enforces it): a run that read someone else's text (messages, comments) is tainted — its write actions and outgoing messages wait for the user's approval; you can't turn on full autonomy, git push or "enabled": true; a "worktree_code" agent needs a flux_op git_worktree right before it.
"#;

/// The builder chat's system prompt: how to talk, how to propose a version, the exact schema,
/// the user's catalog, agents with their models, project groups and, in edit mode, the workflow.
#[allow(clippy::too_many_arguments)]
pub(crate) fn build_builder_system_prompt(
    mode: AiBuilderMode,
    current_flow: Option<&Flow>,
    catalog_summary: &Value,
    enabled_agents: &[String],
    agent_models: &[AgentModelChoices],
    project_groups: &[ProjectGroup],
    project_root: Option<&Path>,
) -> String {
    let models_section = agent_models_section(agent_models);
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
    let example_agent = json!(enabled_agents.first().map_or("...", String::as_str));
    let groups_str = serde_json::to_string(&groups_json).unwrap_or_else(|_| "[]".to_string());

    let mode_section = match (mode, current_flow) {
        (AiBuilderMode::EditCurrent, Some(flow)) => {
            let flow_json = serde_json::to_string_pretty(flow).unwrap_or_else(|_| "{}".to_string());
            format!(
                "TASK MODE: Edit the existing workflow below according to the user's requests.\n\
                 Preserve existing node IDs and settings unless the user asks to change them.\n\
                 CURRENT WORKFLOW JSON:\n```json\n{flow_json}\n```\n"
            )
        }
        _ => "TASK MODE: Create a new workflow from scratch matching the user's requests.\n"
            .to_string(),
    };

    format!(
        "You are Flux's visual automation workflow architect, chatting with the user in a side panel next to the workflow canvas.\n\
         Reply in the user's language, short and plain.\n\
         CONVERSATION RULES:\n\
         - If the request is ambiguous (schedule, which chat or queue, what to do with the result), first ask short clarifying questions: one message, at most 3 questions, no workflow yet.\n\
         - To propose a version, write one or two sentences on what it does, then END the message with exactly one fenced block:\n\
           ```{BLOCK}\n{{ full workflow JSON }}\n```\n\
           Flux applies it to the canvas at once (the user can undo). Always send the FULL workflow, never a fragment, and only one such block per message.\n\
         - If Flux reports that it could not apply your workflow, fix exactly those problems and send the full corrected workflow.\n\
         - A message may start with a <flux-current-workflow> block: the user edited the canvas, that JSON is the current state — build on it.\n\
         - You may use read-only plugin tools to look up real ids (chats, queues, boards); never try to change anything.\n\n\
         AVAILABLE TRIGGERS & PLUGIN TOOLS (use ONLY these plugin_id/trigger_id/tool_name values):\n\
         {catalog_str}\n\n\
         ENABLED AGENTS: {agents_str}\n\
         {models_section}\
         PROJECT GROUPS: {groups_str}\n\
         OPEN PROJECT FOLDER: {project_info}\n\n\
         {FLOW_REFERENCE}\n\
         SCHEMA RULES:\n\
         - Top-level keys: schema_version (1), id (slug), name (concise title in user's language), description, enabled (false), full_autonomy_confirmed (false), scope, nodes, edges, zones.\n\
         - zones are optional groups: coloured frames behind blocks on the canvas. Each: {{\"id\": \"z-intake\", \"title\": \"<short title in the user's language>\", \"tone\": \"input\"|\"autonomous\"|\"approval\"|\"neutral\", \"nodes\": [\"<node ids>\"]}}; Flux fits each frame around its nodes, so omit x/y/width/height. Group consecutive steps of one stage (intake & limits, the agent's work, approval & sending): 2–4 groups for workflows of 6+ blocks, none for tiny ones. When editing, keep existing zones (they have x/y/width/height) unless the user's request changes them; to regroup, send \"nodes\" instead.\n\
         - scope: {{\"kind\": \"global\"}} OR {{\"kind\": \"project\", \"project_id\": \"...\", \"path\": \"...\"}} OR {{\"kind\": \"project_group\", \"group_id\": \"...\"}}.\n\
         - Node structure: {{\"id\": \"unique_slug\", \"title\": \"...\", \"description\": \"...\", \"position\": {{\"x\": 0, \"y\": 0}}, \"kind\": {{...}}}}.\n\
         - \"kind\" object (tagged by \"type\"):\n\
           1. {{\"type\": \"trigger\", \"plugin_id\": \"flux.timer\"|..., \"trigger_id\": \"interval\"|\"cron\"|..., \"settings\": {{...}}, \"filter_self\": true/false, \"stale_after_secs\": 1800, \"pause_policy\": {{\"kind\": \"queue_and_run\"}}|{{\"kind\": \"drop_while_paused\"}}, \"output_port\": \"out\"}}\n\
           2. {{\"type\": \"guard\", \"allow_targets\": [], \"deny_targets\": [], \"cooldown_secs\": 60, \"max_streak\": 3, \"quiet_hours\": null | {{\"start_hour\": 23, \"start_minute\": 0, \"end_hour\": 9, \"end_minute\": 0}}, \"condition\": null}}\n\
           3. {{\"type\": \"quota_router\", \"agents\": [{{\"agent_id\": {example_agent}, \"reserve_5h_pct\": 25}}], \"work_kind\": \"chat\"|\"code\", \"requires_worktree\": false, \"keep_awake\": false, \"ok_port\": \"ok\", \"routes\": []}}\n\
           4. {{\"type\": \"agent\", \"agent\": {{\"kind\": \"from_router\"}}|{{\"kind\": \"specific\", \"agent_id\": \"...\"}}, \"sandbox\": \"read_only\"|\"plan\"|\"worktree_code\", \"allow_git_push\": false, \"protected_branches\": [\"main\", \"master\"], \"prompt\": \"...\", \"max_turns\": 6, \"timeout_secs\": 180, \"model\": null, \"effort\": null, \"reuse_session\": true, \"default_port\": \"done\", \"branches\": []}}\n\
              (For a Fast AI Router, set max_turns: 1, reuse_session: false, branches: [\"reply\", \"ignore\"], default_port: \"ignore\".)\n\
              (When a trigger attaches images such as a video-note storyboard or photo, Flux forwards them automatically to vision-capable agent steps; no template variable is needed for images.)\n\
              (Whenever sandbox is \"worktree_code\", ALWAYS place a flux_op git_worktree node immediately upstream!)\n\
           5. {{\"type\": \"approval\", \"mode\": \"require_approval\", \"title_template\": \"...\", \"channel_template\": \"...\", \"target_template\": \"...\", \"body_template\": \"{{{{last.text}}}}\", \"allow_edit\": true}} (outputs: \"approved\", \"rejected\")\n\
           6. {{\"type\": \"plugin_action\", \"plugin_id\": \"...\", \"tool_name\": \"...\", \"arguments_template\": {{...}}, \"write\": true/false, \"approval\": \"require_approval\", \"output_port\": \"done\"}}\n\
           7. {{\"type\": \"flux_op\", \"op\": \"git_worktree\", \"branch_template\": \"fix/{{{{trigger.key}}}}\", \"cleanup_on_finish\": true}} (output: \"ok\")\n\
              OR {{\"type\": \"flux_op\", \"op\": \"project_check\", \"command\": \"cargo test\", \"timeout_secs\": 300}} (outputs: \"ok\", \"fail\")\n\
              OR {{\"type\": \"flux_op\", \"op\": \"notify\", \"title_template\": \"...\", \"body_template\": \"{{{{last.text}}}}\", \"also_remote\": true}} (output: \"ok\")\n\
              OR {{\"type\": \"flux_op\", \"op\": \"route_project_group\"}} (output: \"ok\")\n\
         - Each edge: {{\"id\": \"e1\", \"from\": \"node_a\", \"from_port\": \"out\", \"to\": \"node_b\", \"to_port\": \"in\"}}.\n\
         - Graph MUST be a valid acyclic DAG with at least one node. Always use \"require_approval\" for approvals & write actions.\n\n\
         {mode_section}",
        BLOCK = FLOW_BLOCK_LANG,
        FLOW_REFERENCE = FLOW_REFERENCE,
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
    agent_models: &[AgentModelChoices],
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
    // Groups: an edit that leaves `zones` out keeps the workflow's groups; frames listed by
    // `nodes` are fitted once the positions are final (below).
    if !obj.contains_key("zones") {
        let kept = match (mode, base_flow) {
            (AiBuilderMode::EditCurrent, Some(base)) => {
                serde_json::to_value(&base.zones).unwrap_or_else(|_| json!([]))
            }
            _ => json!([]),
        };
        obj.insert("zones".to_string(), kept);
    }
    let member_zones = split_builder_zones(obj);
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
                let base_cfg = base_flow
                    .and_then(|b| b.nodes.iter().find(|n| n.id == node.id))
                    .and_then(|n| match &n.kind {
                        NodeKind::Agent(base_cfg) => Some(base_cfg),
                        _ => None,
                    });
                sanitize_agent_model(cfg, base_cfg, agent_models);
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

    // The ids the user bound from private targets stay private while the new version binds them
    // (the builder never sees the private list; it may leave it out).
    let base_private = match (mode, base_flow) {
        (AiBuilderMode::EditCurrent, Some(base)) => base.private_targets.clone(),
        _ => Vec::new(),
    };
    for id in base_private {
        if !flow.private_targets.contains(&id) {
            flow.private_targets.push(id);
        }
    }
    flow.sync_private_targets();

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
    add_member_zones(&mut flow, member_zones);

    Ok(flow)
}

/// A group the builder described by its blocks (`"nodes"`); its frame is computed later.
struct MemberZone {
    id: String,
    title: String,
    tone: ZoneTone,
    nodes: Vec<NodeId>,
}

/// Cleans the builder's `zones` in place: ids made unique, titles trimmed, unknown tones
/// neutral. Groups with explicit geometry and no `nodes` stay in the JSON as they are; groups with
/// `nodes` are taken out and returned (the stored [`flux_flow::Zone`] has no `nodes` field);
/// anything else is dropped.
fn split_builder_zones(obj: &mut serde_json::Map<String, Value>) -> Vec<MemberZone> {
    let raw = match obj.remove("zones") {
        Some(Value::Array(items)) => items,
        _ => Vec::new(),
    };
    let mut fixed = Vec::new();
    let mut members = Vec::new();
    let mut ids: Vec<String> = Vec::new();
    for (idx, item) in raw.into_iter().enumerate() {
        let Value::Object(zone) = item else {
            continue;
        };
        let mut id = zone
            .get("id")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|id| !id.is_empty())
            .map_or_else(|| format!("z-{}", idx + 1), str::to_string);
        let mut n = 2;
        while ids.contains(&id) {
            id = format!("z-{}-{n}", idx + 1);
            n += 1;
        }
        let title = zone
            .get("title")
            .and_then(Value::as_str)
            .map(clean_zone_title)
            .filter(|t| !t.is_empty())
            .unwrap_or_else(|| tr("Block group").to_string());
        let tone = parse_zone_tone(zone.get("tone").and_then(Value::as_str).unwrap_or(""));
        if let Some(Value::Array(listed)) = zone.get("nodes") {
            let mut nodes: Vec<NodeId> = Vec::new();
            for node in listed.iter().filter_map(Value::as_str) {
                let node = NodeId::from(node.trim());
                if !nodes.contains(&node) {
                    nodes.push(node);
                }
            }
            ids.push(id.clone());
            members.push(MemberZone {
                id,
                title,
                tone,
                nodes,
            });
            continue;
        }
        let number = |key: &str| zone.get(key).and_then(Value::as_f64).map(|v| v as f32);
        if let (Some(x), Some(y), Some(width), Some(height)) =
            (number("x"), number("y"), number("width"), number("height"))
            && width > 0.0
            && height > 0.0
        {
            ids.push(id.clone());
            fixed.push(json!({
                "id": id,
                "title": title,
                "tone": tone,
                "x": x,
                "y": y,
                "width": width,
                "height": height,
            }));
        }
    }
    obj.insert("zones".to_string(), Value::Array(fixed));
    members
}

/// Adds the builder's groups around their blocks (unknown blocks dropped, empty groups too).
fn add_member_zones(flow: &mut Flow, zones: Vec<MemberZone>) {
    if zones.is_empty() {
        return;
    }
    let rects = node_world_rects(flow, &HashMap::new(), 2);
    for zone in zones {
        let member_rects: Vec<_> = rects
            .iter()
            .filter(|(id, _)| zone.nodes.contains(id))
            .map(|(_, r)| *r)
            .collect();
        let Some(frame) = fit_zone_around(&member_rects) else {
            continue;
        };
        flow.zones.push(Zone {
            id: zone.id,
            title: zone.title,
            tone: zone.tone,
            x: frame.min_x,
            y: frame.min_y,
            width: frame.width(),
            height: frame.height(),
        });
    }
}

/// Keeps an Agent block's `model`/`effort` only when its agent offers them (`agent_models`), or
/// when they are what the block already had before an edit (`base`: the user's own choice).
/// A model class (`@fast`, `@strong`) stays on any block; a block fed by a router gets only a
/// class and a common effort.
fn sanitize_agent_model(
    cfg: &mut AgentNodeConfig,
    base: Option<&AgentNodeConfig>,
    agent_models: &[AgentModelChoices],
) {
    let kept_from_base = |value: &Option<String>, base_value: Option<&Option<String>>| {
        value.is_some() && base_value == Some(value)
    };
    let base_model = base.map(|b| &b.model);
    let base_effort = base.map(|b| &b.effort);
    if kept_from_base(&cfg.model, base_model) && kept_from_base(&cfg.effort, base_effort) {
        return;
    }
    let class = cfg.model.as_deref().is_some_and(is_model_class);
    match &cfg.agent {
        AgentSelection::FromRouter => {
            // The router's agent is known only when the run gets there: a class, not a model.
            if !class && !kept_from_base(&cfg.model, base_model) {
                cfg.model = None;
            }
            if !kept_from_base(&cfg.effort, base_effort)
                && !cfg
                    .effort
                    .as_deref()
                    .is_some_and(|e| ROUTER_EFFORTS.contains(&e))
            {
                cfg.effort = None;
            }
        }
        AgentSelection::Specific { agent_id } => {
            let choices = agent_models.iter().find(|a| &a.agent_id == agent_id);
            let model = cfg
                .model
                .as_deref()
                .and_then(|id| choices.and_then(|c| c.models.iter().find(|m| m.id == id)));
            if model.is_none() && !class && !kept_from_base(&cfg.model, base_model) {
                cfg.model = None;
            }
            let effort_ok = cfg.effort.as_deref().is_some_and(|effort| match model {
                Some(model) => model.efforts.iter().any(|e| e == effort),
                None if cfg.model.is_none() || class => {
                    choices.is_some_and(|c| c.efforts.iter().any(|e| e == effort))
                }
                // A model kept from before the edit that this machine doesn't list: only the
                // effort it had too.
                None => false,
            });
            if !effort_ok && !kept_from_base(&cfg.effort, base_effort) {
                cfg.effort = None;
            }
        }
    }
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

/// The info string of the fenced block that carries a proposed workflow in the builder chat.
pub(crate) const FLOW_BLOCK_LANG: &str = "flux-flow";

/// The body of the last complete ```flux-flow block in an assistant message, if any.
pub(crate) fn extract_flow_block(text: &str) -> Option<&str> {
    let opener = format!("```{FLOW_BLOCK_LANG}");
    let start = text.rfind(&opener)?;
    let after = &text[start + opener.len()..];
    let body_start = after.find('\n')? + 1;
    let body = &after[body_start..];
    let end = body.find("```")?;
    Some(body[..end].trim())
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

        let flow = parse_and_sanitize_ai_flow(
            hostile_reply,
            AiBuilderMode::CreateNew,
            None,
            &[],
            None,
            &[],
        )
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
            parse_and_sanitize_ai_flow(cyclic, AiBuilderMode::CreateNew, None, &[], None, &[])
                .is_err(),
            "cyclic AI workflow must be rejected"
        );

        let mut base = crate::flows::templates::create_blank_flow(&[], None);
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
            &[],
        )
        .unwrap();
        assert_eq!(edited.id, FlowId::from("keep-my-id"));
        assert!(
            !edited.enabled,
            "AI-edited flows must be disabled for human review before going live"
        );
    }

    #[test]
    fn builder_targets_list_only_chats_available_to_agents() {
        let target = |id: &str, open: bool, private: bool| AutomationTarget {
            id: id.into(),
            title: format!("title {id}"),
            detail: Some("Group · +7".into()),
            open,
            private,
        };
        let mut targets = vec![
            target("1:-100", true, false),
            target("1:101", false, false),
            target("hidden:abc", false, true),
            target("hidden:open", true, true),
        ];
        let listed = builder_targets(&targets);
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0]["id"], "1:-100");
        assert_eq!(listed[0]["detail"], "Group · +7");
        let text = serde_json::to_string(&listed).unwrap();
        assert!(!text.contains("hidden:"), "{text}");
        targets.extend((0..80).map(|i| target(&format!("1:{i}"), true, false)));
        assert_eq!(builder_targets(&targets).len(), BUILDER_TARGETS_CAP);

        // The prompt carries the catalog's targets and the binding rules.
        let catalog = json!({ "installed_plugins": [{ "plugin_id": "flux.fluxgram",
            "targets": builder_targets(&targets) }] });
        let prompt = build_builder_system_prompt(
            AiBuilderMode::CreateNew,
            None,
            &catalog,
            &[],
            &[],
            &[],
            None,
        );
        assert!(prompt.contains("1:-100"));
        assert!(!prompt.contains("hidden:abc"));
        assert!(prompt.contains("never invent an id"));
    }

    #[test]
    fn an_edit_keeps_hidden_chat_ids_and_privacy() {
        let mut base = crate::flows::templates::create_blank_flow(&[], None);
        base.id = FlowId::from("hidden-flow");
        base.private_targets = vec!["hidden:abc".into()];
        base.private = true;
        let edit = |chat: &str| {
            format!(
                r#"```json
        {{
          "name": "Reply",
          "nodes": [
            {{ "id": "t", "title": "T", "kind": {{ "type": "trigger", "plugin_id": "flux.fluxgram", "trigger_id": "new-message", "settings": {{ "filter": {{ "chat": ["{chat}", "1:-100"] }} }}, "filter_self": true, "stale_after_secs": 1800, "pause_policy": {{ "kind": "queue_and_run" }}, "output_port": "out" }} }}
          ],
          "edges": []
        }}
        ```"#
            )
        };
        let kept = parse_and_sanitize_ai_flow(
            &edit("hidden:abc"),
            AiBuilderMode::EditCurrent,
            Some(&base),
            &[],
            None,
            &[],
        )
        .unwrap();
        assert_eq!(kept.private_targets, ["hidden:abc"]);
        assert!(kept.private);
        // Unbound by the user's request: no longer private.
        let dropped = parse_and_sanitize_ai_flow(
            &edit("1:5"),
            AiBuilderMode::EditCurrent,
            Some(&base),
            &[],
            None,
            &[],
        )
        .unwrap();
        assert!(dropped.private_targets.is_empty());
        assert!(!dropped.private);
    }

    fn claude_choices() -> Vec<AgentModelChoices> {
        let efforts = |ids: &[&str]| ids.iter().map(|e| (*e).to_string()).collect::<Vec<_>>();
        vec![AgentModelChoices {
            agent_id: "claude".into(),
            models: vec![
                ModelChoice {
                    id: "opus".into(),
                    name: "Opus".into(),
                    efforts: efforts(&["low", "medium", "high", "xhigh", "max"]),
                },
                ModelChoice {
                    id: "haiku".into(),
                    name: "Haiku".into(),
                    efforts: Vec::new(),
                },
            ],
            efforts: efforts(&["low", "medium", "high", "xhigh", "max"]),
        }]
    }

    /// A one-node flow with an Agent block `agent` (JSON) carrying `model`/`effort` (JSON values).
    fn agent_reply(agent: &str, model: &str, effort: &str) -> String {
        format!(
            r#"```json
{{ "name": "M", "nodes": [ {{ "id": "a", "title": "A", "kind": {{
  "type": "agent", "agent": {agent}, "sandbox": "read_only", "allow_git_push": false,
  "protected_branches": ["main"], "prompt": "p", "max_turns": 1, "timeout_secs": 60,
  "model": {model}, "effort": {effort}, "reuse_session": false, "default_port": "done",
  "branches": [] }} }} ], "edges": [] }}
```"#
        )
    }

    fn sanitized_model(
        reply: &str,
        base: Option<&Flow>,
        choices: &[AgentModelChoices],
    ) -> (Option<String>, Option<String>) {
        let mode = if base.is_some() {
            AiBuilderMode::EditCurrent
        } else {
            AiBuilderMode::CreateNew
        };
        let flow = parse_and_sanitize_ai_flow(reply, mode, base, &[], None, choices).unwrap();
        match &flow.nodes[0].kind {
            NodeKind::Agent(cfg) => (cfg.model.clone(), cfg.effort.clone()),
            other => panic!("expected an agent node, got {other:?}"),
        }
    }

    const CLAUDE: &str = r#"{ "kind": "specific", "agent_id": "claude" }"#;
    const ROUTER: &str = r#"{ "kind": "from_router" }"#;

    #[test]
    fn sanitizer_keeps_listed_model_and_effort_of_specific_agent() {
        let choices = claude_choices();
        let some = |s: &str| Some(s.to_string());
        assert_eq!(
            sanitized_model(
                &agent_reply(CLAUDE, r#""opus""#, r#""high""#),
                None,
                &choices
            ),
            (some("opus"), some("high"))
        );
        // No model: an effort the agent lists stays.
        assert_eq!(
            sanitized_model(&agent_reply(CLAUDE, "null", r#""low""#), None, &choices),
            (None, some("low"))
        );
        assert_eq!(
            sanitized_model(&agent_reply(CLAUDE, "null", "null"), None, &choices),
            (None, None)
        );
    }

    #[test]
    fn sanitizer_drops_unknown_model_and_effort() {
        let choices = claude_choices();
        // A model the agent doesn't offer goes; the effort stays only if the agent lists it.
        assert_eq!(
            sanitized_model(
                &agent_reply(CLAUDE, r#""gpt-9""#, r#""high""#),
                None,
                &choices
            ),
            (None, Some("high".into()))
        );
        assert_eq!(
            sanitized_model(
                &agent_reply(CLAUDE, r#""gpt-9""#, r#""turbo""#),
                None,
                &choices
            ),
            (None, None)
        );
        // A model without efforts: no effort.
        assert_eq!(
            sanitized_model(
                &agent_reply(CLAUDE, r#""haiku""#, r#""high""#),
                None,
                &choices
            ),
            (Some("haiku".into()), None)
        );
        // An agent with no known models (not probed / not enabled): nothing stays.
        let gemini = r#"{ "kind": "specific", "agent_id": "gemini" }"#;
        assert_eq!(
            sanitized_model(
                &agent_reply(gemini, r#""opus""#, r#""low""#),
                None,
                &choices
            ),
            (None, None)
        );
    }

    #[test]
    fn sanitizer_router_agent_gets_no_model_and_only_common_effort() {
        let choices = claude_choices();
        assert_eq!(
            sanitized_model(
                &agent_reply(ROUTER, r#""opus""#, r#""medium""#),
                None,
                &choices
            ),
            (None, Some("medium".into()))
        );
        assert_eq!(
            sanitized_model(&agent_reply(ROUTER, "null", r#""max""#), None, &choices),
            (None, None)
        );
    }

    #[test]
    fn sanitizer_keeps_users_own_choice_on_edit() {
        // The block already had a model this machine doesn't list: an edit keeps it.
        let reply = agent_reply(CLAUDE, r#""claude-opus-4-1""#, r#""high""#);
        let mut base = parse_and_sanitize_ai_flow(
            &agent_reply(CLAUDE, "null", "null"),
            AiBuilderMode::CreateNew,
            None,
            &[],
            None,
            &[],
        )
        .unwrap();
        if let NodeKind::Agent(cfg) = &mut base.nodes[0].kind {
            cfg.model = Some("claude-opus-4-1".into());
            cfg.effort = Some("high".into());
        }
        assert_eq!(
            sanitized_model(&reply, Some(&base), &claude_choices()),
            (Some("claude-opus-4-1".into()), Some("high".into()))
        );
        // A new unknown value in the same edit is still dropped.
        let changed = agent_reply(CLAUDE, r#""claude-opus-4-1""#, r#""ultra""#);
        assert_eq!(
            sanitized_model(&changed, Some(&base), &claude_choices()),
            (Some("claude-opus-4-1".into()), None)
        );
    }

    #[test]
    fn router_example_uses_an_enabled_agent() {
        let prompt = build_builder_system_prompt(
            AiBuilderMode::CreateNew,
            None,
            &json!({}),
            &["chatgpt".into()],
            &[],
            &[],
            None,
        );
        assert!(prompt.contains(r#""agent_id": "chatgpt", "reserve_5h_pct""#));
        assert!(!prompt.contains(r#""agent_id": "claude""#));
    }

    #[test]
    fn prompt_lists_agent_models_and_rules() {
        let prompt = build_builder_system_prompt(
            AiBuilderMode::CreateNew,
            None,
            &json!({}),
            &["claude".to_string()],
            &claude_choices(),
            &[],
            None,
        );
        assert!(prompt.contains(r#""agent_id":"claude""#));
        assert!(prompt.contains(r#""id":"opus""#));
        assert!(prompt.contains("MODEL RULES"));
        let without = build_builder_system_prompt(
            AiBuilderMode::CreateNew,
            None,
            &json!({}),
            &[],
            &[],
            &[],
            None,
        );
        assert!(without.contains("AGENT MODELS: unknown"));
        assert!(prompt.contains("```flux-flow"));
    }

    #[test]
    fn flow_block_is_found_only_when_complete() {
        let reply = "Вот вариант.\n```flux-flow\n{\"name\": \"A\"}\n```\n";
        assert_eq!(extract_flow_block(reply), Some("{\"name\": \"A\"}"));
        assert_eq!(extract_flow_block("```flux-flow\n{\"name\""), None);
        assert_eq!(extract_flow_block("```json\n{}\n```"), None);
        let two = "```flux-flow\n{\"v\": 1}\n```\nи\n```flux-flow\n{\"v\": 2}\n```";
        assert_eq!(extract_flow_block(two), Some("{\"v\": 2}"));
    }

    use super::super::zones::{ZONE_PAD_X, zone_contains_node, zone_rect};

    const THREE_NOTIFIES: &str = r#"
          "nodes": [
            { "id": "a", "title": "A", "kind": { "type": "flux_op", "op": "notify", "title_template": "x", "body_template": "y", "also_remote": false } },
            { "id": "b", "title": "B", "kind": { "type": "flux_op", "op": "notify", "title_template": "x", "body_template": "y", "also_remote": false } },
            { "id": "c", "title": "C", "kind": { "type": "flux_op", "op": "notify", "title_template": "x", "body_template": "y", "also_remote": false } }
          ],
          "edges": [
            { "id": "e1", "from": "a", "from_port": "ok", "to": "b", "to_port": "in" },
            { "id": "e2", "from": "b", "from_port": "ok", "to": "c", "to_port": "in" }
          ]"#;

    #[test]
    fn sanitizer_fits_builder_groups_around_their_blocks_after_layout() {
        let reply = format!(
            r#"{{ "name": "Groups", {THREE_NOTIFIES},
              "zones": [
                {{ "id": "z-in", "title": "  Приём\nлишнее ", "tone": "input", "nodes": ["a", "b", "ghost", "a"] }},
                {{ "id": "z-in", "title": "Отправка", "tone": "purple", "nodes": ["c"] }},
                {{ "id": "z-empty", "title": "Пусто", "tone": "approval", "nodes": ["ghost"] }},
                {{ "id": "z-bare", "title": "Без всего" }}
              ] }}"#
        );
        let flow =
            parse_and_sanitize_ai_flow(&reply, AiBuilderMode::CreateNew, None, &[], None, &[])
                .unwrap();
        assert_eq!(
            flow.zones.len(),
            2,
            "empty and shapeless groups are dropped"
        );
        let intake = &flow.zones[0];
        assert_eq!(intake.title, "Приём");
        assert_eq!(intake.tone, ZoneTone::Input);
        let send = &flow.zones[1];
        assert_ne!(send.id, intake.id, "repeated ids are made unique");
        assert_eq!(send.tone, ZoneTone::Neutral, "unknown tones are neutral");

        // The frames wrap the blocks where auto-layout finally put them.
        let rects = node_world_rects(&flow, &HashMap::new(), 2);
        let rect_of = |id: &str| rects.iter().find(|(n, _)| n.as_str() == id).unwrap().1;
        let expected = fit_zone_around(&[rect_of("a"), rect_of("b")]).unwrap();
        assert_eq!((intake.x, intake.y), (expected.min_x, expected.min_y));
        assert_eq!(
            (intake.width, intake.height),
            (expected.width(), expected.height())
        );
        let r = zone_rect(send);
        assert!(zone_contains_node(r, rect_of("c")));
        assert!(!zone_contains_node(r, rect_of("a")));
    }

    #[test]
    fn sanitizer_keeps_existing_groups_on_edit() {
        let mut base = crate::flows::templates::create_blank_flow(&[], None);
        base.zones.push(Zone {
            id: "z-old".into(),
            title: "Old".into(),
            tone: ZoneTone::Approval,
            x: 10.0,
            y: 20.0,
            width: 400.0,
            height: 300.0,
        });
        let positioned = THREE_NOTIFIES
            .replace(
                r#""title": "A","#,
                r#""title": "A", "position": {"x": 40, "y": 80},"#,
            )
            .replace(
                r#""title": "B","#,
                r#""title": "B", "position": {"x": 400, "y": 80},"#,
            )
            .replace(
                r#""title": "C","#,
                r#""title": "C", "position": {"x": 760, "y": 80},"#,
            );

        // The agent left `zones` out: the workflow's groups survive.
        let omitted = format!(r#"{{ "name": "Edit", {positioned} }}"#);
        let edited = parse_and_sanitize_ai_flow(
            &omitted,
            AiBuilderMode::EditCurrent,
            Some(&base),
            &[],
            None,
            &[],
        )
        .unwrap();
        assert_eq!(edited.zones, base.zones);

        // The agent sent them back with their geometry and added one by blocks.
        let sent = format!(
            r#"{{ "name": "Edit", {positioned}, "zones": [
                {{ "id": "z-old", "title": "Old", "tone": "approval", "x": 10, "y": 20, "width": 400, "height": 300 }},
                {{ "id": "z-new", "title": "New", "tone": "autonomous", "nodes": ["c"] }}
            ] }}"#
        );
        let edited = parse_and_sanitize_ai_flow(
            &sent,
            AiBuilderMode::EditCurrent,
            Some(&base),
            &[],
            None,
            &[],
        )
        .unwrap();
        assert_eq!(edited.zones[0], base.zones[0]);
        assert_eq!(edited.zones[1].id, "z-new");
        assert_eq!(edited.zones[1].x, 760.0 - ZONE_PAD_X);

        // A new workflow never inherits groups it did not describe.
        let fresh = parse_and_sanitize_ai_flow(
            &omitted,
            AiBuilderMode::CreateNew,
            Some(&base),
            &[],
            None,
            &[],
        )
        .unwrap();
        assert!(fresh.zones.is_empty());
    }
}
