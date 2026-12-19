use std::path::Path;

use flux_flow::{Flow, ProjectGroup, TIMER_PLUGIN_ID};
use flux_plugin::automation::AutomationTarget;
use gpui::App;
use serde_json::{Value, json};

use crate::flows::model::ai_builder::{AgentModelChoices, AiBuilderMode, FLOW_BLOCK_LANG};
use crate::flows::model::catalog::{
    SchemaProperty, SchemaValueKind, installed_plugin_entries, load_tool_schema_properties,
    load_trigger_payload_properties, load_trigger_schema_properties,
};
use crate::i18n;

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

#[cfg(test)]
mod tests {
    use super::*;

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
}
