//! Unified block catalog, node instantiation factories, and plugin JSON-schema parameter loader
//! for the Automations visual builder (ADR-045, Part 3b).
//!
//! Shared between the left sidebar "Blocks" tab, the `+ Block` / mid-wire `+` block picker modal,
//! and the node Inspector (which reads plugin `tools/*.json` and trigger settings schemas).

use std::collections::{BTreeMap, HashSet};
use std::sync::Arc;

use flux_flow::model::{DEFAULT_PROTECTED_BRANCHES, DEFAULT_STALE_AFTER_SECS};
use flux_flow::{
    AgentNodeConfig, AgentSelection, ApprovalConfig, ApprovalMode, Flow, FluxOpConfig, GuardConfig,
    LayoutPoint, Node, NodeKind, PausePolicy, PluginActionConfig, QuietHours, QuotaRouterConfig,
    SandboxProfile, TriggerConfig, WorkKind,
};
use flux_plugin::registry::PluginEntry;
use gpui::{App, Hsla};
use serde_json::{Map, Value, json};

use super::geometry::{Pt, unique_node_id};
use crate::base::icons::IconName;
use crate::base::theme::UiColors;
use crate::flows::templates::default_candidates;
use crate::flows::view::canvas_view::{node_accent_color, node_icon_name};
use crate::i18n::{self, tr, trf};

/// One structured parameter parsed from a plugin tool or trigger JSON schema (`properties`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SchemaProperty {
    pub name: String,
    /// The property's `title`, untranslated (API 0.9: "Chat" on a tool's target argument).
    pub title: String,
    pub description: String,
    pub kind: SchemaValueKind,
    pub required: bool,
    pub enum_values: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SchemaValueKind {
    String,
    Integer,
    Number,
    Boolean,
    Json,
}

/// One trigger option declared by an installed plugin manifest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PluginTriggerChoice {
    pub id: String,
    pub title: String,
    pub description: String,
}

/// One draggable / pickable block entry shown in the Blocks tab and the `+ Block` picker.
#[derive(Debug, Clone)]
pub(crate) struct CatalogItem {
    /// Stable identifier used for GPUI element IDs, drag payloads, and UI scenarios.
    pub id: String,
    pub title: String,
    pub subtitle: String,
    pub source: String,
    pub icon: IconName,
    pub color: Hsla,
    pub is_trigger: bool,
    pub template: CatalogTemplate,
}

/// Recipe for instantiating a fresh [`Node`] from a [`CatalogItem`].
#[derive(Debug, Clone)]
pub(crate) enum CatalogTemplate {
    PluginTrigger {
        plugin_id: String,
        trigger_id: String,
        title: String,
        description: String,
    },
    PluginAction {
        plugin_id: String,
        tool_name: String,
        title: String,
        description: String,
        write: bool,
        target_arg: Option<String>,
        default_arguments: Value,
        draft_field: Option<String>,
    },
    FastAiRouter,
    AgentSession,
    QuotaRouter,
    HumanApproval,
    AntiLoopGuard,
    QuietHoursGuard,
    TimerTrigger,
    NotifyOp,
    ProjectCheckOp,
    GitWorktreeOp,
    RouteProjectGroupOp,
}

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

/// The approval card's target and channel of a new action block of `plugin_id` whose tool's
/// target argument is `target_arg`: the trigger's target.
pub(crate) fn default_action_templates(
    plugin_id: &str,
    target_arg: Option<&str>,
) -> (Option<String>, Option<String>) {
    match (plugin_id, target_arg) {
        ("flux.fluxgram", Some("chat")) => (
            Some("{{trigger.chat}}".to_string()),
            Some("FluxGram · {{trigger.chat_title}}".to_string()),
        ),
        ("flux.yandex", Some("key")) => (
            Some("{{trigger.key}}".to_string()),
            Some(format!("{} · {{{{trigger.key}}}}", tr("Yandex Tracker"))),
        ),
        (_, Some(field)) => (Some(format!("{{{{trigger.{field}}}}}")), None),
        _ => (None, None),
    }
}

fn default_protected() -> Vec<String> {
    DEFAULT_PROTECTED_BRANCHES
        .iter()
        .map(|s| (*s).to_string())
        .collect()
}

/// Collects every currently enabled plugin entry from `FlowsModel`'s window-independent plugin
/// registry cache and running background services (never queries `cx.windows()`, which skips the
/// active window during GPUI event dispatch).
pub(crate) fn installed_plugin_entries(cx: &App) -> Vec<Arc<PluginEntry>> {
    let mut seen = HashSet::new();
    let mut entries = Vec::new();
    if let Some(model) = crate::flows::service::global(cx) {
        for entry in model.read(cx).plugin_entries() {
            if seen.insert(entry.id().to_string()) {
                entries.push(Arc::clone(entry));
            }
        }
    }
    for entry in crate::plugins::plugin_services::running_tool_services(cx) {
        if seen.insert(entry.id().to_string()) {
            entries.push(entry);
        }
    }
    entries
}

/// Resolves a human-readable localized display name for any plugin ID (built-in or third-party).
pub(crate) fn plugin_display_name(plugin_id: &str, cx: &App) -> String {
    match plugin_id {
        "flux.fluxgram" => "FluxGram".to_string(),
        "flux.yandex" => tr("Yandex Tracker").to_string(),
        "flux.remote" => "Flux Remote".to_string(),
        "flux.timer" => tr("Schedule").to_string(),
        other => {
            let lang = i18n::lang_code();
            for entry in installed_plugin_entries(cx) {
                if entry.id() == other {
                    let name = entry.translate(lang, &entry.manifest.name);
                    if !name.trim().is_empty() {
                        return name.to_string();
                    }
                }
            }
            if !other.trim().is_empty() {
                other.to_string()
            } else {
                tr("Plugin").to_string()
            }
        }
    }
}

/// Lists trigger choices declared by `plugin_id` in installed plugins (with localized titles).
pub(crate) fn plugin_trigger_choices(plugin_id: &str, cx: &App) -> Vec<PluginTriggerChoice> {
    let lang = i18n::lang_code();
    for entry in installed_plugin_entries(cx) {
        if entry.id() == plugin_id && !entry.manifest.triggers.is_empty() {
            return entry
                .manifest
                .triggers
                .iter()
                .map(|trig| PluginTriggerChoice {
                    id: trig.id.clone(),
                    title: entry.translate(lang, &trig.title).to_string(),
                    description: entry.translate(lang, &trig.description).to_string(),
                })
                .collect();
        }
    }
    Vec::new()
}

/// A plugin trigger's target (API 0.9): the payload field a flow binds by
/// `settings.filter[<field>]`, and the picker's title translated by the plugin ("Chat" → «Чат»).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TriggerTarget {
    pub field: String,
    pub title: String,
}

/// The target of `plugin_id`'s trigger `trigger_id`, when its manifest declares `target-field`.
pub(crate) fn trigger_target(plugin_id: &str, trigger_id: &str, cx: &App) -> Option<TriggerTarget> {
    let lang = i18n::lang_code();
    let entry = installed_plugin_entries(cx)
        .into_iter()
        .find(|e| e.id() == plugin_id)?;
    let trig = entry.manifest.trigger(trigger_id)?;
    let field = trig.target_field.clone()?;
    let title = trig
        .target_title
        .as_deref()
        .map(|t| entry.translate(lang, t).to_string())
        .unwrap_or_else(|| field.clone());
    Some(TriggerTarget { field, title })
}

/// The target argument of `plugin_id`'s tool `tool_name` (`target-arg`) and its label: the schema
/// property's `title` translated by the plugin, else the plugin's trigger target title, else the
/// argument's name.
pub(crate) fn tool_target_arg(plugin_id: &str, tool_name: &str, cx: &App) -> Option<TriggerTarget> {
    let lang = i18n::lang_code();
    let entry = installed_plugin_entries(cx)
        .into_iter()
        .find(|e| e.id() == plugin_id)?;
    let tool = entry.manifest.tools.iter().find(|t| t.name == tool_name)?;
    let field = tool.target_arg.clone()?;
    let schema_title = tool
        .schema
        .as_deref()
        .and_then(|p| entry.files.read(p))
        .map(|bytes| parse_json_schema_properties(&bytes))
        .and_then(|props| props.into_iter().find(|p| p.name == field))
        .map(|p| p.title)
        .filter(|t| !t.trim().is_empty());
    let title = schema_title
        .or_else(|| {
            entry
                .manifest
                .triggers
                .iter()
                .find_map(|t| t.target_title.clone())
        })
        .map(|t| entry.translate(lang, &t).to_string())
        .unwrap_or_else(|| field.clone());
    Some(TriggerTarget { field, title })
}

/// Loads structured JSON-schema properties for a plugin's `[[tools]]` action.
pub(crate) fn load_tool_schema_properties(
    plugin_id: &str,
    tool_name: &str,
    cx: &App,
) -> Vec<SchemaProperty> {
    for entry in installed_plugin_entries(cx) {
        if entry.id() == plugin_id
            && let Some(tool) = entry.manifest.tools.iter().find(|t| t.name == tool_name)
        {
            let Some(schema_path) = tool.schema.as_deref() else {
                return Vec::new();
            };
            let Some(bytes) = entry.files.read(schema_path) else {
                return Vec::new();
            };
            return parse_json_schema_properties(&bytes);
        }
    }
    Vec::new()
}

/// Loads structured JSON-schema properties for a plugin's `[[triggers]]` settings, if declared.
pub(crate) fn load_trigger_schema_properties(
    plugin_id: &str,
    trigger_id: &str,
    cx: &App,
) -> Vec<SchemaProperty> {
    for entry in installed_plugin_entries(cx) {
        if entry.id() == plugin_id
            && let Some(trig) = entry.manifest.triggers.iter().find(|t| t.id == trigger_id)
        {
            let Some(schema_path) = trig.settings_schema.as_deref() else {
                return Vec::new();
            };
            let Some(bytes) = entry.files.read(schema_path) else {
                return Vec::new();
            };
            return parse_json_schema_properties(&bytes);
        }
    }
    Vec::new()
}

/// Loads the fields of a plugin trigger's events (`payload-schema`), if declared: what
/// `{{trigger.<field>}}` holds in its workflows.
pub(crate) fn load_trigger_payload_properties(
    plugin_id: &str,
    trigger_id: &str,
    cx: &App,
) -> Vec<SchemaProperty> {
    for entry in installed_plugin_entries(cx) {
        if entry.id() == plugin_id
            && let Some(trig) = entry.manifest.triggers.iter().find(|t| t.id == trigger_id)
        {
            let Some(schema_path) = trig.payload_schema.as_deref() else {
                return Vec::new();
            };
            let Some(bytes) = entry.files.read(schema_path) else {
                return Vec::new();
            };
            return parse_json_schema_properties(&bytes);
        }
    }
    Vec::new()
}

/// Parses `"properties"` and `"required"` from a standard JSON Schema object file.
pub(crate) fn parse_json_schema_properties(bytes: &[u8]) -> Vec<SchemaProperty> {
    let Ok(root) = serde_json::from_slice::<Value>(bytes) else {
        return Vec::new();
    };
    let required: HashSet<String> = root
        .get("required")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default();
    let Some(props) = root.get("properties").and_then(Value::as_object) else {
        return Vec::new();
    };
    let mut out: Vec<SchemaProperty> = props
        .iter()
        .map(|(name, spec)| {
            let kind = match spec.get("type").and_then(Value::as_str) {
                Some("integer") => SchemaValueKind::Integer,
                Some("number") => SchemaValueKind::Number,
                Some("boolean") => SchemaValueKind::Boolean,
                Some("string") => SchemaValueKind::String,
                _ => SchemaValueKind::Json,
            };
            let description = spec
                .get("description")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string();
            let enum_values = spec
                .get("enum")
                .and_then(Value::as_array)
                .map(|arr| {
                    arr.iter()
                        .filter_map(|v| v.as_str().map(str::to_string))
                        .collect()
                })
                .unwrap_or_default();
            let title = spec
                .get("title")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string();
            SchemaProperty {
                name: name.clone(),
                title,
                description,
                kind,
                required: required.contains(name),
                enum_values,
            }
        })
        .collect();
    // Required fields first, then alphabetical for stable predictable Inspector layout.
    out.sort_by(|a, b| {
        b.required
            .cmp(&a.required)
            .then_with(|| a.name.cmp(&b.name))
    });
    out
}

/// Builds sensible starter JSON arguments for a newly dropped plugin tool block.
fn default_tool_arguments(
    plugin_id: &str,
    tool_name: &str,
    props: &[SchemaProperty],
) -> (Value, Option<String>) {
    match (plugin_id, tool_name) {
        ("flux.fluxgram", "send_message") => (
            json!({
                "chat": "{{trigger.chat}}",
                "text": "{{approved.text}}",
                "reply_to": "{{trigger.message_id}}",
            }),
            Some("text".to_string()),
        ),
        ("flux.fluxgram", "add_reaction") => (
            json!({
                "chat": "{{trigger.chat}}",
                "message_id": "{{trigger.message_id}}",
                "emoji": "👀",
            }),
            None,
        ),
        ("flux.yandex", "add_comment") => (
            json!({
                "key": "{{trigger.key}}",
                "text": "{{approved.text}}",
            }),
            Some("text".to_string()),
        ),
        ("flux.yandex", "transition_task") => (
            json!({
                "key": "{{trigger.key}}",
                "transition": "inReview",
                "comment": "{{last.text}}",
            }),
            Some("comment".to_string()),
        ),
        _ => {
            let mut map = Map::new();
            let mut draft = None;
            for prop in props {
                if prop.name == "text" || prop.name == "comment" || prop.name == "body" {
                    draft.get_or_insert_with(|| prop.name.clone());
                }
                if prop.required {
                    let placeholder = match prop.kind {
                        SchemaValueKind::Boolean => Value::Bool(false),
                        SchemaValueKind::Integer => Value::from(0),
                        SchemaValueKind::Number => Value::from(0.0),
                        SchemaValueKind::String => {
                            if prop.name == "text" || prop.name == "body" {
                                Value::String("{{last.text}}".into())
                            } else {
                                Value::String(format!("{{{{trigger.{}}}}}", prop.name))
                            }
                        }
                        SchemaValueKind::Json => Value::Object(Map::new()),
                    };
                    map.insert(prop.name.clone(), placeholder);
                }
            }
            (Value::Object(map), draft)
        }
    }
}

/// Builds the full grouped block catalog (installed plugin triggers/actions + built-in core blocks).
pub(crate) fn collect_block_catalog(ui: UiColors, cx: &App) -> Vec<(String, Vec<CatalogItem>)> {
    let lang = i18n::lang_code();
    let mut plugin_groups: BTreeMap<String, Vec<CatalogItem>> = BTreeMap::new();
    let mut seen_keys = HashSet::new();

    for entry in installed_plugin_entries(cx) {
        let plugin_id = entry.id().to_string();
        if entry.manifest.triggers.is_empty() && entry.manifest.tools.is_empty() {
            continue;
        }
        let plugin_name = entry.translate(lang, &entry.manifest.name).to_string();
        let group = trf("Plugin · {0}", &[&plugin_name]);
        let list = plugin_groups.entry(group).or_default();

        for trig in &entry.manifest.triggers {
            let key = format!("trigger:{plugin_id}:{}", trig.id);
            if !seen_keys.insert(key.clone()) {
                continue;
            }
            let title = entry.translate(lang, &trig.title).to_string();
            let desc = if trig.description.is_empty() {
                tr("Plugin trigger").to_string()
            } else {
                entry.translate(lang, &trig.description).to_string()
            };
            let preview_kind = NodeKind::Trigger(TriggerConfig {
                plugin_id: plugin_id.clone(),
                trigger_id: trig.id.clone(),
                settings: Value::Null,
                filter_self: true,
                stale_after_secs: 0,
                coalesce_key_path: None,
                pause_policy: PausePolicy::QueueAndRun,
                output_port: "out".into(),
            });
            list.push(CatalogItem {
                id: key,
                title: title.clone(),
                subtitle: desc.clone(),
                source: plugin_name.clone(),
                icon: node_icon_name(&preview_kind),
                color: node_accent_color(&preview_kind, ui),
                is_trigger: true,
                template: CatalogTemplate::PluginTrigger {
                    plugin_id: plugin_id.clone(),
                    trigger_id: trig.id.clone(),
                    title,
                    description: desc,
                },
            });
        }

        for tool in &entry.manifest.tools {
            let key = format!("action:{plugin_id}:{}", tool.name);
            if !seen_keys.insert(key.clone()) {
                continue;
            }
            let title = if tool.title.is_empty() {
                tool.name.clone()
            } else {
                entry.translate(lang, &tool.title).to_string()
            };
            let props = tool
                .schema
                .as_deref()
                .and_then(|p| entry.files.read(p))
                .map(|bytes| parse_json_schema_properties(&bytes))
                .unwrap_or_default();
            let (default_arguments, draft_field) =
                default_tool_arguments(&plugin_id, &tool.name, &props);
            let preview_kind = NodeKind::PluginAction(PluginActionConfig {
                plugin_id: plugin_id.clone(),
                tool_name: tool.name.clone(),
                arguments_template: Value::Null,
                write: tool.write,
                approval: ApprovalMode::RequireApproval,
                target_template: None,
                target_arg_field: tool.target_arg.clone(),
                channel_template: None,
                draft_field: draft_field.clone(),
                output_port: "done".into(),
            });
            let subtitle = if tool.write {
                tr("Plugin write action (with approval by default)").to_string()
            } else {
                tr("Plugin read action").to_string()
            };
            list.push(CatalogItem {
                id: key,
                title: title.clone(),
                subtitle: subtitle.clone(),
                source: plugin_name.clone(),
                icon: node_icon_name(&preview_kind),
                color: node_accent_color(&preview_kind, ui),
                is_trigger: false,
                template: CatalogTemplate::PluginAction {
                    plugin_id: plugin_id.clone(),
                    tool_name: tool.name.clone(),
                    title,
                    description: subtitle,
                    write: tool.write,
                    target_arg: tool.target_arg.clone(),
                    default_arguments,
                    draft_field,
                },
            });
        }
    }

    let mut groups: Vec<(String, Vec<CatalogItem>)> = plugin_groups.into_iter().collect();

    groups.push((
        tr("Triggers").to_string(),
        vec![CatalogItem {
            id: "core:timer".into(),
            title: tr("Schedule / Timer").to_string(),
            subtitle: tr("Runs the workflow periodically on an interval or cron schedule")
                .to_string(),
            source: tr("Schedule").to_string(),
            icon: IconName::Clock,
            color: ui.info,
            is_trigger: true,
            template: CatalogTemplate::TimerTrigger,
        }],
    ));

    groups.push((
        tr("Agents").to_string(),
        vec![
            CatalogItem {
                id: "core:fast-router".into(),
                title: tr("Fast AI Router").to_string(),
                subtitle: tr("Classifies the event in a single turn and routes by branch")
                    .to_string(),
                source: tr("Agents").to_string(),
                icon: IconName::Bolt,
                color: ui.accent,
                is_trigger: false,
                template: CatalogTemplate::FastAiRouter,
            },
            CatalogItem {
                id: "core:agent".into(),
                title: tr("Agent session").to_string(),
                subtitle: tr("Runs an agent in project scope with sandbox rules").to_string(),
                source: tr("Agents").to_string(),
                icon: IconName::Agents,
                color: ui.accent,
                is_trigger: false,
                template: CatalogTemplate::AgentSession,
            },
        ],
    ));

    groups.push((
        tr("Quotas, guards & control").to_string(),
        vec![
            CatalogItem {
                id: "core:quota".into(),
                title: tr("Limits and country").to_string(),
                subtitle: tr("Picks an available agent while keeping quota in reserve").to_string(),
                source: tr("Flux Core").to_string(),
                icon: IconName::Gauge,
                color: ui.orange,
                is_trigger: false,
                template: CatalogTemplate::QuotaRouter,
            },
            CatalogItem {
                id: "core:approval".into(),
                title: tr("Human approval").to_string(),
                subtitle: tr("Pauses the branch and sends a draft card to Pulse & Flux Remote")
                    .to_string(),
                source: tr("Flux Core").to_string(),
                icon: IconName::Shield,
                color: ui.warning,
                is_trigger: false,
                template: CatalogTemplate::HumanApproval,
            },
            CatalogItem {
                id: "core:guard".into(),
                title: tr("Filter & Anti-loop").to_string(),
                subtitle: tr("Limits reply frequency, filters targets, and checks conditions")
                    .to_string(),
                source: tr("Flux Core").to_string(),
                icon: IconName::Filter,
                color: ui.amber,
                is_trigger: false,
                template: CatalogTemplate::AntiLoopGuard,
            },
            CatalogItem {
                id: "core:quiet-hours".into(),
                title: tr("Quiet Hours").to_string(),
                subtitle: tr(
                    "Pauses incoming events during night hours and queues them until morning",
                )
                .to_string(),
                source: tr("Flux Core").to_string(),
                icon: IconName::Moon,
                color: ui.violet,
                is_trigger: false,
                template: CatalogTemplate::QuietHoursGuard,
            },
        ],
    ));

    groups.push((
        tr("Notifications & Flux Core").to_string(),
        vec![
            CatalogItem {
                id: "core:notify".into(),
                title: tr("Notification / Flux Remote").to_string(),
                subtitle: tr("Posts an update in Flux and optionally forwards it to Flux Remote")
                    .to_string(),
                source: "Flux Remote".to_string(),
                icon: IconName::Phone,
                color: ui.violet,
                is_trigger: false,
                template: CatalogTemplate::NotifyOp,
            },
            CatalogItem {
                id: "core:project-check".into(),
                title: tr("Project check").to_string(),
                subtitle: tr("Runs tests or build check command to verify zero new errors")
                    .to_string(),
                source: "Flux".to_string(),
                icon: IconName::Terminal,
                color: ui.violet,
                is_trigger: false,
                template: CatalogTemplate::ProjectCheckOp,
            },
            CatalogItem {
                id: "core:git-worktree".into(),
                title: tr("Git worktree").to_string(),
                subtitle: tr("Isolates background code tasks without switching your branch")
                    .to_string(),
                source: "Flux".to_string(),
                icon: IconName::Branch,
                color: ui.violet,
                is_trigger: false,
                template: CatalogTemplate::GitWorktreeOp,
            },
            CatalogItem {
                id: "core:route-project-group".into(),
                title: tr("Project routing").to_string(),
                subtitle: tr("Selects the target repository from a project group by event rules")
                    .to_string(),
                source: "Flux".to_string(),
                icon: IconName::Folder,
                color: ui.violet,
                is_trigger: false,
                template: CatalogTemplate::RouteProjectGroupOp,
            },
        ],
    ));

    groups
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_tool_schema_properties_with_required_first() {
        let raw = br#"{
          "type": "object",
          "properties": {
            "reply_to": { "type": "string", "description": "Reply id" },
            "chat": { "type": "string", "description": "Chat key" },
            "limit": { "type": "integer", "description": "Max count" },
            "text": { "type": "string", "description": "Message body" }
          },
          "required": ["chat", "text"]
        }"#;
        let props = parse_json_schema_properties(raw);
        let names: Vec<&str> = props.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, vec!["chat", "text", "limit", "reply_to"]);
        assert!(props[0].required);
        assert!(props[1].required);
        assert!(!props[2].required);
        assert_eq!(props[2].kind, SchemaValueKind::Integer);
    }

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
