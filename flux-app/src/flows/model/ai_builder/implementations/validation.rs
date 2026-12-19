use std::collections::HashMap;
use std::path::Path;

use flux_flow::model::{DEFAULT_PROTECTED_BRANCHES, FLOW_SCHEMA_VERSION};
use flux_flow::{
    AgentNodeConfig, AgentSelection, ApprovalMode, EdgeId, Flow, FlowId, NodeId, NodeKind,
    TIMER_PLUGIN_ID, Zone,
};
use serde_json::{Value, json};

use crate::flows::model::ai_builder::{
    AgentModelChoices, AiBuilderMode, MemberZone, extract_json_object,
};
use crate::flows::model::geometry::{NODE_WIDTH, auto_layout_flow};
use crate::flows::model::zones::{
    clean_zone_title, fit_zone_around, node_world_rects, parse_zone_tone,
};
use crate::flows::models::is_model_class;
use crate::flows::templates::unique_flow_id;
use crate::i18n::tr;

/// Effort ids every agent understands: an Agent block fed by a router may get only these.
const ROUTER_EFFORTS: [&str; 3] = ["low", "medium", "high"];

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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flows::model::ai_builder::{ModelChoice, build_builder_system_prompt};
    use flux_flow::ZoneTone;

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

    use crate::flows::model::zones::{ZONE_PAD_X, zone_contains_node, zone_rect};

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
