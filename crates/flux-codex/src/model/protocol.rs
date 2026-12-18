//! Tolerant Codex app-server v2 JSON-RPC builders and response parsers.
//!
//! Verified against Codex CLI 0.178.0 schemas and captured traces (`PROTOCOL.md`). Unknown fields
//! and optional extensions never fail parsing.

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use base64::Engine;
use flux_agent::mcp_bridge::McpServerEntry;
use flux_agent::{
    AuthMethod, EffortOption, LimitGroup, LimitStatus, LimitWindow, ModeOption, ModeRole,
    ModelOption, RateLimits, SavedSession, SlashCommand, UserInput,
};
use serde_json::{Map, Value, json};

/// Mode ID for full autopilot inside Flux (applied per-turn as `approvalPolicy: "never"`, never
/// baked into process startup flags so toggling back immediately restores approvals).
pub const BYPASS_PERMISSIONS_MODE_ID: &str = "bypass-permissions";

/// Parsed result of `initialize`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InitializeResult {
    pub user_agent: Option<String>,
    pub cli_version: Option<String>,
    pub codex_home: Option<PathBuf>,
    pub platform_os: Option<String>,
}

/// Parsed result of `account/read`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AccountInfo {
    pub authenticated: bool,
    pub requires_openai_auth: bool,
    pub account_type: Option<String>,
    pub email: Option<String>,
    pub plan_type: Option<String>,
    pub workspace_name: Option<String>,
}

impl AccountInfo {
    pub fn tier_label(&self) -> Option<String> {
        if let Some(plan) = self.plan_type.as_deref() {
            return format_plan_type(plan);
        }
        if self.account_type.as_deref() == Some("apiKey") {
            return Some("API Key".to_string());
        }
        None
    }
}

/// Parsed page from `model/list`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ModelListPage {
    pub models: Vec<ModelOption>,
    pub default_model: Option<String>,
    pub next_cursor: Option<String>,
}

/// Parsed metadata from `thread/start`, `thread/resume`, or `thread/read`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ThreadMetadata {
    pub thread_id: String,
    pub title: Option<String>,
    pub cwd: Option<PathBuf>,
    pub model: Option<String>,
    pub effort: Option<String>,
    pub ephemeral: bool,
    pub path: Option<PathBuf>,
    pub branch: Option<String>,
    pub updated_at: Option<SystemTime>,
}

/// Parsed page from `thread/list`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ThreadListPage {
    pub threads: Vec<ListedThread>,
    pub next_cursor: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListedThread {
    pub id: String,
    pub cwd: PathBuf,
    pub title: String,
    pub prompt: Option<String>,
    pub branch: Option<String>,
    pub updated_at: SystemTime,
    pub path: Option<PathBuf>,
    pub ephemeral: bool,
}

/// Configuration knobs serialized into `thread/start` and `thread/resume`.
#[derive(Debug, Clone)]
pub struct ThreadConfigParams<'a> {
    pub cwd: &'a Path,
    pub ephemeral: bool,
    pub model: Option<&'a str>,
    pub sandbox: &'a str,
    pub approval_policy: &'a str,
    pub developer_instructions: Option<&'a str>,
    pub mcp_server: Option<&'a McpServerEntry>,
    pub additional_dirs: &'a [PathBuf],
    pub image_generation: bool,
}

// --- Request builders ---

pub fn initialize_params(client_version: &str, experimental_api: bool) -> Value {
    json!({
        "clientInfo": {
            "name": "flux",
            "title": "Flux",
            "version": client_version,
        },
        "capabilities": {
            "experimentalApi": experimental_api,
        }
    })
}

pub fn account_read_params(refresh_token: bool) -> Value {
    json!({ "refreshToken": refresh_token })
}

pub fn model_list_params(cursor: Option<&str>) -> Value {
    let mut params = Map::new();
    if let Some(cursor) = cursor.filter(|c| !c.is_empty()) {
        params.insert("cursor".into(), json!(cursor));
    }
    Value::Object(params)
}

pub fn rate_limits_read_params() -> Value {
    json!({})
}

pub fn skills_list_params(cwd: &Path) -> Value {
    json!({ "cwds": [cwd.to_string_lossy()] })
}

pub fn thread_start_params(cfg: &ThreadConfigParams<'_>) -> Value {
    let mut params = Map::new();
    params.insert("cwd".into(), json!(cfg.cwd.to_string_lossy()));
    params.insert("ephemeral".into(), json!(cfg.ephemeral));
    params.insert("sandbox".into(), json!(cfg.sandbox));
    params.insert("approvalPolicy".into(), json!(cfg.approval_policy));
    params.insert("approvalsReviewer".into(), json!("user"));
    if let Some(model) = cfg.model.filter(|m| !m.is_empty()) {
        params.insert("model".into(), json!(model));
    }
    if let Some(instructions) = cfg.developer_instructions.filter(|s| !s.trim().is_empty()) {
        params.insert("developerInstructions".into(), json!(instructions));
    }
    if let Some(config) = build_thread_config_map(cfg) {
        params.insert("config".into(), Value::Object(config));
    }
    Value::Object(params)
}

pub fn thread_resume_params(thread_id: &str, cfg: &ThreadConfigParams<'_>) -> Value {
    let mut params = Map::new();
    params.insert("threadId".into(), json!(thread_id));
    params.insert("cwd".into(), json!(cfg.cwd.to_string_lossy()));
    params.insert("excludeTurns".into(), json!(true));
    params.insert("sandbox".into(), json!(cfg.sandbox));
    params.insert("approvalPolicy".into(), json!(cfg.approval_policy));
    params.insert("approvalsReviewer".into(), json!("user"));
    if let Some(model) = cfg.model.filter(|m| !m.is_empty()) {
        params.insert("model".into(), json!(model));
    }
    if let Some(instructions) = cfg.developer_instructions.filter(|s| !s.trim().is_empty()) {
        params.insert("developerInstructions".into(), json!(instructions));
    }
    if let Some(config) = build_thread_config_map(cfg) {
        params.insert("config".into(), Value::Object(config));
    }
    Value::Object(params)
}

/// The thread `config` overrides. Codex applies each key as a dotted path that replaces what is
/// there, so every key points at a leaf: a nested `features` or `mcp_servers` table would wipe
/// the user's own `config.toml` tables (measured on Codex CLI 0.178).
fn build_thread_config_map(cfg: &ThreadConfigParams<'_>) -> Option<Map<String, Value>> {
    let mut config = Map::new();
    if let Some(entry) = cfg.mcp_server {
        let mut env_map = Map::new();
        for (key, value) in &entry.env {
            env_map.insert(key.clone(), json!(value));
        }
        let mut server = Map::new();
        server.insert("command".into(), json!(entry.command));
        server.insert("args".into(), json!(entry.args));
        if !env_map.is_empty() {
            server.insert("env".into(), Value::Object(env_map));
        }
        config.insert(format!("mcp_servers.{}", entry.name), Value::Object(server));
    }
    if !cfg.image_generation {
        config.insert("features.image_generation".into(), json!(false));
    }
    if !cfg.additional_dirs.is_empty() && cfg.sandbox == "workspace-write" {
        let roots: Vec<String> = cfg
            .additional_dirs
            .iter()
            .map(|dir| dir.to_string_lossy().into_owned())
            .collect();
        config.insert(
            "sandbox_workspace_write.writable_roots".into(),
            json!(roots),
        );
    }
    (!config.is_empty()).then_some(config)
}

pub fn thread_list_params(cwd: &Path, cursor: Option<&str>) -> Value {
    let mut params = Map::new();
    params.insert("cwd".into(), json!(cwd.to_string_lossy()));
    if let Some(cursor) = cursor.filter(|c| !c.is_empty()) {
        params.insert("cursor".into(), json!(cursor));
    }
    Value::Object(params)
}

pub fn thread_read_params(thread_id: &str) -> Value {
    json!({ "threadId": thread_id, "includeTurns": false })
}

pub fn thread_turns_list_params(thread_id: &str, cursor: Option<&str>) -> Value {
    let mut params = Map::new();
    params.insert("threadId".into(), json!(thread_id));
    params.insert("sortDirection".into(), json!("asc"));
    if let Some(cursor) = cursor.filter(|c| !c.is_empty()) {
        params.insert("cursor".into(), json!(cursor));
    }
    Value::Object(params)
}

pub fn thread_items_list_params(
    thread_id: &str,
    turn_id: Option<&str>,
    cursor: Option<&str>,
) -> Value {
    let mut params = Map::new();
    params.insert("threadId".into(), json!(thread_id));
    params.insert("sortDirection".into(), json!("asc"));
    if let Some(turn_id) = turn_id.filter(|t| !t.is_empty()) {
        params.insert("turnId".into(), json!(turn_id));
    }
    if let Some(cursor) = cursor.filter(|c| !c.is_empty()) {
        params.insert("cursor".into(), json!(cursor));
    }
    Value::Object(params)
}

pub fn thread_name_set_params(thread_id: &str, name: &str) -> Value {
    json!({ "threadId": thread_id, "name": name })
}

pub fn thread_delete_params(thread_id: &str) -> Value {
    json!({ "threadId": thread_id })
}

pub fn thread_unsubscribe_params(thread_id: &str) -> Value {
    json!({ "threadId": thread_id })
}

pub fn encode_user_input(input: &UserInput) -> Vec<Value> {
    let mut items = Vec::new();
    if !input.text.is_empty() || input.images.is_empty() {
        items.push(json!({
            "type": "text",
            "text": input.text,
        }));
    }
    for image in &input.images {
        let b64 = base64::engine::general_purpose::STANDARD.encode(image.data.load());
        let mime = if image.media_type.trim().is_empty() {
            "image/png"
        } else {
            image.media_type.as_str()
        };
        items.push(json!({
            "type": "image",
            "url": format!("data:{mime};base64,{b64}"),
        }));
    }
    items
}

#[allow(clippy::too_many_arguments)]
pub fn turn_start_params(
    thread_id: &str,
    input: &UserInput,
    model: Option<&str>,
    effort: Option<&str>,
    approval_policy: Option<&str>,
    sandbox_policy: Option<&Value>,
    collaboration_mode: Option<&Value>,
) -> Value {
    let mut params = Map::new();
    params.insert("threadId".into(), json!(thread_id));
    params.insert("input".into(), Value::Array(encode_user_input(input)));
    params.insert("approvalsReviewer".into(), json!("user"));
    if let Some(model) = model.filter(|m| !m.is_empty()) {
        params.insert("model".into(), json!(model));
    }
    if let Some(effort) = effort.filter(|e| !e.is_empty()) {
        params.insert("effort".into(), json!(effort));
    }
    if let Some(policy) = approval_policy.filter(|p| !p.is_empty()) {
        params.insert("approvalPolicy".into(), json!(policy));
    }
    if let Some(sandbox) = sandbox_policy {
        params.insert("sandboxPolicy".into(), sandbox.clone());
    }
    if let Some(collab) = collaboration_mode {
        params.insert("collaborationMode".into(), collab.clone());
    }
    Value::Object(params)
}

pub fn turn_steer_params(thread_id: &str, expected_turn_id: &str, input: &UserInput) -> Value {
    json!({
        "threadId": thread_id,
        "expectedTurnId": expected_turn_id,
        "input": encode_user_input(input),
    })
}

pub fn turn_interrupt_params(thread_id: &str, turn_id: &str) -> Value {
    json!({
        "threadId": thread_id,
        "turnId": turn_id,
    })
}

/// Builds a `SandboxPolicy` object for `turn/start` from a `SandboxMode` string and extra writable
/// directories.
pub fn sandbox_policy_json(sandbox_mode: &str, additional_dirs: &[PathBuf]) -> Value {
    match sandbox_mode {
        "read-only" => json!({ "type": "readOnly", "networkAccess": false }),
        "danger-full-access" => json!({ "type": "dangerFullAccess" }),
        _ => {
            let roots: Vec<String> = additional_dirs
                .iter()
                .map(|dir| dir.to_string_lossy().into_owned())
                .collect();
            json!({
                "type": "workspaceWrite",
                "writableRoots": roots,
                "networkAccess": false,
            })
        }
    }
}

// --- Response parsers ---

pub fn parse_initialize(result: &Value) -> InitializeResult {
    let user_agent = result["userAgent"].as_str().map(str::to_string);
    let cli_version = user_agent
        .as_deref()
        .and_then(parse_version_from_user_agent);
    let codex_home = result["codexHome"]
        .as_str()
        .filter(|s| !s.is_empty())
        .map(PathBuf::from);
    let platform_os = result["platformOs"].as_str().map(str::to_string);
    InitializeResult {
        user_agent,
        cli_version,
        codex_home,
        platform_os,
    }
}

fn parse_version_from_user_agent(user_agent: &str) -> Option<String> {
    let first = user_agent.split_whitespace().next()?;
    let version = first.split_once('/').map_or(first, |(_, v)| v);
    version
        .chars()
        .next()
        .is_some_and(|ch| ch.is_ascii_digit())
        .then(|| version.to_string())
}

pub fn parse_account(result: &Value) -> AccountInfo {
    let requires_openai_auth = result["requiresOpenaiAuth"].as_bool().unwrap_or(true);
    let account = result.get("account").filter(|v| v.is_object());
    let authenticated = account.is_some() || !requires_openai_auth;
    let account_type = account.and_then(|a| a["type"].as_str()).map(str::to_string);
    let email = account
        .and_then(|a| a["email"].as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let plan_type = account
        .and_then(|a| a["planType"].as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let workspace_name = account
        .and_then(|a| a["workspaceName"].as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    AccountInfo {
        authenticated,
        requires_openai_auth,
        account_type,
        email,
        plan_type,
        workspace_name,
    }
}

pub fn default_auth_methods() -> Vec<AuthMethod> {
    vec![
        AuthMethod {
            id: "chatgpt".into(),
            name: "ChatGPT".into(),
            description: "Sign in with your ChatGPT account (codex login).".into(),
        },
        AuthMethod {
            id: "api-key".into(),
            name: "OpenAI API Key".into(),
            description: "Authenticate using OPENAI_API_KEY or codex login --with-api-key.".into(),
        },
    ]
}

pub fn parse_model_list(result: &Value) -> ModelListPage {
    let mut models = Vec::new();
    let mut default_model = None;

    for item in result["data"].as_array().into_iter().flatten() {
        if item["hidden"].as_bool().unwrap_or(false) {
            continue;
        }
        let Some(id) = item["id"]
            .as_str()
            .or_else(|| item["model"].as_str())
            .filter(|s| !s.is_empty())
        else {
            continue;
        };
        if item["isDefault"].as_bool().unwrap_or(false) && default_model.is_none() {
            default_model = Some(id.to_string());
        }
        let display_name = item["displayName"]
            .as_str()
            .filter(|s| !s.is_empty())
            .unwrap_or(id)
            .to_string();
        let description = item["description"].as_str().unwrap_or_default().to_string();
        let resolved = item["model"]
            .as_str()
            .filter(|m| !m.is_empty() && *m != id)
            .map(str::to_string);
        let efforts = parse_model_efforts(&item["supportedReasoningEfforts"]);
        models.push(ModelOption {
            id: id.to_string(),
            display_name,
            description,
            resolved,
            efforts,
            disabled: false,
            supports_auto_mode: true,
        });
    }

    let next_cursor = result["nextCursor"]
        .as_str()
        .filter(|s| !s.is_empty())
        .map(str::to_string);

    ModelListPage {
        models,
        default_model,
        next_cursor,
    }
}

fn parse_model_efforts(value: &Value) -> Vec<EffortOption> {
    let mut out = Vec::new();
    for entry in value.as_array().into_iter().flatten() {
        let Some(id) = entry["reasoningEffort"]
            .as_str()
            .or_else(|| entry.as_str())
            .filter(|s| !s.is_empty())
        else {
            continue;
        };
        if out.iter().any(|e: &EffortOption| e.id == id) {
            continue;
        }
        out.push(EffortOption {
            id: id.to_string(),
            name: format_effort_name(id),
        });
    }
    out
}

pub fn format_effort_name(id: &str) -> String {
    match id {
        "none" => "None".into(),
        "minimal" => "Minimal".into(),
        "low" => "Low".into(),
        "medium" => "Medium".into(),
        "high" => "High".into(),
        "xhigh" => "Extra".into(),
        "max" => "Max".into(),
        "ultra" => "Ultra".into(),
        "persistent" => "Persistent".into(),
        other => {
            let mut chars = other.chars();
            match chars.next() {
                Some(first) => format!("{}{}", first.to_uppercase(), chars.as_str()),
                None => String::new(),
            }
        }
    }
}

/// Collects the ordered union of efforts supported across `models`, falling back to
/// [`codex_default_efforts`].
pub fn collect_efforts_from_models(models: &[ModelOption]) -> Vec<EffortOption> {
    let mut out: Vec<EffortOption> = Vec::new();
    for model in models {
        for effort in &model.efforts {
            if !out.iter().any(|existing| existing.id == effort.id) {
                out.push(effort.clone());
            }
        }
    }
    if out.is_empty() {
        codex_default_efforts()
    } else {
        out
    }
}

/// Parses `account/rateLimits/read` responses and `account/rateLimits/updated` notifications into
/// [`RateLimits`].
///
/// Selects 5-hour vs weekly buckets from `windowDurationMins` rather than assuming fixed
/// primary/secondary ordering (`PROTOCOL.md`).
pub fn parse_rate_limits(value: &Value) -> Option<RateLimits> {
    let snapshot = value
        .get("rateLimits")
        .filter(|v| v.is_object())
        .or_else(|| {
            (value.get("primary").is_some() || value.get("secondary").is_some()).then_some(value)
        })?;

    let (five_hour, seven_day) = extract_windows(snapshot);

    let mut groups = Vec::new();
    if let Some(by_id) = value.get("rateLimitsByLimitId").and_then(Value::as_object) {
        let mut entries: Vec<(&String, &Value)> = by_id.iter().collect();
        entries.sort_by_key(|(a, _)| *a);
        for (limit_id, entry) in entries {
            if !entry.is_object() {
                continue;
            }
            let (g_5h, g_7d) = extract_windows(entry);
            if g_5h.is_none() && g_7d.is_none() {
                continue;
            }
            let name = entry["limitName"]
                .as_str()
                .filter(|s| !s.trim().is_empty())
                .unwrap_or(limit_id.as_str())
                .to_string();
            let description = entry["normalModelSlug"]
                .as_str()
                .filter(|s| !s.trim().is_empty())
                .map(str::to_string);
            groups.push(LimitGroup {
                name,
                description,
                five_hour: g_5h,
                seven_day: g_7d,
            });
        }
    }
    // Keep groups only when there are genuinely multiple quota pools.
    if groups.len() <= 1 {
        groups.clear();
    }

    if five_hour.is_none() && seven_day.is_none() && groups.is_empty() {
        return None;
    }

    let ordinary_allowed = value["ordinaryUsageAllowed"].as_bool();
    let reached = snapshot
        .get("rateLimitReachedType")
        .is_some_and(|v| !v.is_null())
        || snapshot["spendControlReached"].as_bool() == Some(true)
        || ordinary_allowed == Some(false);
    let max_util = [five_hour, seven_day]
        .into_iter()
        .flatten()
        .map(|w| w.utilization)
        .fold(0.0f32, f32::max);
    let status = if reached || max_util >= 1.0 {
        LimitStatus::Rejected
    } else if max_util >= 0.8 {
        LimitStatus::Warning
    } else {
        LimitStatus::Allowed
    };

    Some(RateLimits {
        status,
        five_hour,
        seven_day,
        groups,
    })
}

fn extract_windows(snapshot: &Value) -> (Option<LimitWindow>, Option<LimitWindow>) {
    let mut five_hour = None;
    let mut seven_day = None;

    for (slot, fallback_short) in [("primary", true), ("secondary", false)] {
        let Some(obj) = snapshot.get(slot).filter(|v| v.is_object()) else {
            continue;
        };
        let Some(used_percent) = obj["usedPercent"]
            .as_f64()
            .or_else(|| obj["usedPercent"].as_i64().map(|v| v as f64))
        else {
            continue;
        };
        let utilization = (used_percent as f32 / 100.0).clamp(0.0, 1.0);
        let resets_at = obj["resetsAt"]
            .as_i64()
            .and_then(unix_secs_to_system_time)
            .unwrap_or(UNIX_EPOCH);
        let window = LimitWindow {
            utilization,
            resets_at,
        };
        let duration_mins = obj["windowDurationMins"].as_i64();
        let is_short = match duration_mins {
            Some(mins) => mins <= 24 * 60,
            None => fallback_short,
        };
        if is_short && five_hour.is_none() {
            five_hour = Some(window);
        } else if !is_short && seven_day.is_none() {
            seven_day = Some(window);
        } else if five_hour.is_none() {
            five_hour = Some(window);
        } else if seven_day.is_none() {
            seven_day = Some(window);
        }
    }

    (five_hour, seven_day)
}

pub fn parse_skills_list(result: &Value) -> Vec<SlashCommand> {
    let mut commands = Vec::new();
    for group in result["data"].as_array().into_iter().flatten() {
        for skill in group["skills"].as_array().into_iter().flatten() {
            if skill["enabled"].as_bool() == Some(false) {
                continue;
            }
            let Some(name) = skill["name"]
                .as_str()
                .map(str::trim)
                .filter(|s| !s.is_empty())
            else {
                continue;
            };
            if commands.iter().any(|cmd: &SlashCommand| cmd.name == name) {
                continue;
            }
            let description = skill["description"]
                .as_str()
                .unwrap_or_default()
                .to_string();
            commands.push(SlashCommand {
                name: name.to_string(),
                description,
                argument_hint: None,
                aliases: Vec::new(),
                builtin: skill["scope"].as_str() == Some("system"),
            });
        }
    }
    commands
}

pub fn parse_thread_metadata(result: &Value) -> ThreadMetadata {
    let thread = result
        .get("thread")
        .filter(|v| v.is_object())
        .unwrap_or(result);
    let thread_id = thread["id"].as_str().unwrap_or_default().to_string();
    let title = thread["name"]
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let cwd = result["cwd"]
        .as_str()
        .or_else(|| thread["cwd"].as_str())
        .filter(|s| !s.is_empty())
        .map(PathBuf::from);
    let model = result["model"]
        .as_str()
        .or_else(|| thread["model"].as_str())
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let effort = result["reasoningEffort"]
        .as_str()
        .or_else(|| thread["reasoningEffort"].as_str())
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let ephemeral = thread["ephemeral"].as_bool().unwrap_or(false);
    let path = thread["path"]
        .as_str()
        .filter(|s| !s.is_empty())
        .map(PathBuf::from);
    let branch = thread["gitInfo"]["branch"]
        .as_str()
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let updated_at = thread["updatedAt"]
        .as_i64()
        .or_else(|| thread["recencyAt"].as_i64())
        .or_else(|| thread["createdAt"].as_i64())
        .and_then(unix_secs_to_system_time);
    ThreadMetadata {
        thread_id,
        title,
        cwd,
        model,
        effort,
        ephemeral,
        path,
        branch,
        updated_at,
    }
}

pub fn parse_thread_list(result: &Value) -> ThreadListPage {
    let mut threads = Vec::new();
    for item in result["data"].as_array().into_iter().flatten() {
        let Some(id) = item["id"].as_str().filter(|s| !s.is_empty()) else {
            continue;
        };
        let ephemeral = item["ephemeral"].as_bool().unwrap_or(false);
        let cwd = PathBuf::from(item["cwd"].as_str().unwrap_or_default());
        let name = item["name"]
            .as_str()
            .map(str::trim)
            .filter(|s| !s.is_empty());
        let preview = item["preview"]
            .as_str()
            .map(str::trim)
            .filter(|s| !s.is_empty());
        let title = name.or(preview).unwrap_or("Untitled Session").to_string();
        let prompt = preview.map(str::to_string);
        let branch = item["gitInfo"]["branch"]
            .as_str()
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        let updated_at = item["updatedAt"]
            .as_i64()
            .or_else(|| item["recencyAt"].as_i64())
            .or_else(|| item["createdAt"].as_i64())
            .and_then(unix_secs_to_system_time)
            .unwrap_or(UNIX_EPOCH);
        let path = item["path"]
            .as_str()
            .filter(|s| !s.is_empty())
            .map(PathBuf::from);
        threads.push(ListedThread {
            id: id.to_string(),
            cwd,
            title,
            prompt,
            branch,
            updated_at,
            path,
            ephemeral,
        });
    }
    let next_cursor = result["nextCursor"]
        .as_str()
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    ThreadListPage {
        threads,
        next_cursor,
    }
}

/// Filters listed threads to non-ephemeral sessions matching `cwd` and sorts newest first.
pub fn filter_threads_for_cwd(
    threads: Vec<ListedThread>,
    cwd: &Path,
    agent_id: &str,
) -> Vec<SavedSession> {
    let target = canonical_or_owned(cwd);
    let mut matched: Vec<SavedSession> = threads
        .into_iter()
        .filter(|entry| !entry.ephemeral && canonical_or_owned(&entry.cwd) == target)
        .map(|entry| {
            let size = entry
                .path
                .as_ref()
                .and_then(|p| std::fs::metadata(p).ok())
                .map(|m| m.len());
            SavedSession {
                agent_id: agent_id.into(),
                id: entry.id,
                title: entry.title,
                prompt: entry.prompt,
                branch: entry.branch,
                modified: entry.updated_at,
                size,
                path: entry.path,
            }
        })
        .collect();
    matched.sort_by_key(|a| std::cmp::Reverse(a.modified));
    matched
}

fn canonical_or_owned(path: &Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

pub(crate) fn unix_secs_to_system_time(secs: i64) -> Option<SystemTime> {
    u64::try_from(secs)
        .ok()
        .map(|s| UNIX_EPOCH + Duration::from_secs(s))
}

pub(crate) fn unix_ms_to_system_time(ms: i64) -> Option<SystemTime> {
    u64::try_from(ms)
        .ok()
        .map(|m| UNIX_EPOCH + Duration::from_millis(m))
}

pub fn format_plan_type(plan: &str) -> Option<String> {
    let label = match plan {
        "free" => "ChatGPT Free",
        "go" => "ChatGPT Go",
        "plus" => "ChatGPT Plus",
        "pro" => "ChatGPT Pro",
        "prolite" => "ChatGPT Pro Lite",
        "promax" => "ChatGPT Pro Max",
        "team" => "ChatGPT Team",
        "business" | "self_serve_business_prolite" | "self_serve_business_usage_based" => {
            "ChatGPT Business"
        }
        "enterprise" | "ent26" | "enterprise_cbp_automation" | "enterprise_cbp_usage_based" => {
            "ChatGPT Enterprise"
        }
        "edu" | "edu_plus" | "edu_pro" => "ChatGPT Edu",
        "unknown" | "" => return None,
        other => return Some(format!("ChatGPT ({other})")),
    };
    Some(label.to_string())
}

pub fn mode_role_from_id(id: &str) -> ModeRole {
    match id {
        "default" => ModeRole::Default,
        "accept-edits" | "acceptEdits" => ModeRole::AcceptEdits,
        "plan" => ModeRole::Plan,
        "auto" => ModeRole::Auto,
        "dontAsk" | "dont-ask" => ModeRole::DontAsk,
        "bypassPermissions" | "bypass-permissions" | "yolo" => ModeRole::BypassPermissions,
        _ => ModeRole::Custom,
    }
}

/// Default execution modes exposed for ChatGPT sessions in Flux.
pub fn codex_default_modes() -> Vec<ModeOption> {
    vec![
        ModeOption {
            id: "default".into(),
            name: "Default".into(),
            description: "Ask before edits and commands according to your approval policy.".into(),
            role: ModeRole::Default,
        },
        ModeOption {
            id: "accept-edits".into(),
            name: "Accept edits".into(),
            description: "Approve file edits in the workspace without asking.".into(),
            role: ModeRole::AcceptEdits,
        },
        ModeOption {
            id: "plan".into(),
            name: "Plan".into(),
            description: "Read-only planning before executing changes.".into(),
            role: ModeRole::Plan,
        },
        ModeOption {
            id: BYPASS_PERMISSIONS_MODE_ID.into(),
            name: "Bypass permissions".into(),
            description: "Approve edits and commands automatically without asking.".into(),
            role: ModeRole::BypassPermissions,
        },
    ]
}

/// Default reasoning effort levels known before the first `model/list` completes.
pub fn codex_default_efforts() -> Vec<EffortOption> {
    vec![
        EffortOption {
            id: "low".into(),
            name: "Low".into(),
        },
        EffortOption {
            id: "medium".into(),
            name: "Medium".into(),
        },
        EffortOption {
            id: "high".into(),
            name: "High".into(),
        },
        EffortOption {
            id: "xhigh".into(),
            name: "Extra".into(),
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_initialize_account_models_and_skills_from_catalog_shape() {
        let init = parse_initialize(&json!({
            "userAgent": "flux/0.178.0 (Mac OS 27.0.1; arm64)",
            "codexHome": "/fixture/home",
            "platformOs": "macos"
        }));
        assert_eq!(init.cli_version.as_deref(), Some("0.178.0"));
        assert_eq!(init.platform_os.as_deref(), Some("macos"));

        let signed_out = parse_account(&json!({
            "account": null,
            "requiresOpenaiAuth": true
        }));
        assert!(!signed_out.authenticated);

        let signed_in = parse_account(&json!({
            "account": {
                "type": "chatgpt",
                "email": "dev@example.com",
                "planType": "plus"
            },
            "requiresOpenaiAuth": true
        }));
        assert!(signed_in.authenticated);
        assert_eq!(signed_in.email.as_deref(), Some("dev@example.com"));
        assert_eq!(signed_in.tier_label().as_deref(), Some("ChatGPT Plus"));

        let page = parse_model_list(&json!({
            "data": [{
                "id": "gpt-6.3-astra",
                "model": "gpt-6.3-astra",
                "displayName": "GPT-6.3-Astra",
                "description": "Most capable.",
                "hidden": false,
                "isDefault": true,
                "supportedReasoningEfforts": [
                    {"reasoningEffort": "low", "description": "Fast"},
                    {"reasoningEffort": "xhigh", "description": "Extra"}
                ]
            }],
            "nextCursor": "c2"
        }));
        assert_eq!(page.models.len(), 1);
        assert_eq!(page.default_model.as_deref(), Some("gpt-6.3-astra"));
        assert_eq!(page.next_cursor.as_deref(), Some("c2"));
        assert_eq!(page.models[0].efforts[1].name, "Extra");
    }

    #[test]
    fn parses_rate_limits_by_window_duration_regardless_of_slot_order() {
        // Put the 7-day window in `primary` and 5-hour window in `secondary` to verify we classify
        // by `windowDurationMins` rather than assuming fixed ordering (`PROTOCOL.md`).
        let limits = parse_rate_limits(&json!({
            "rateLimits": {
                "primary": {
                    "usedPercent": 42,
                    "windowDurationMins": 10080,
                    "resetsAt": 1798000000
                },
                "secondary": {
                    "usedPercent": 85,
                    "windowDurationMins": 300,
                    "resetsAt": 1797500000
                },
                "planType": "plus"
            },
            "ordinaryUsageAllowed": true
        }))
        .unwrap();

        assert_eq!(limits.status, LimitStatus::Warning);
        let five_h = limits.five_hour.unwrap();
        let seven_d = limits.seven_day.unwrap();
        assert!((five_h.utilization - 0.85).abs() < 0.001);
        assert!((seven_d.utilization - 0.42).abs() < 0.001);
        assert_eq!(
            five_h
                .resets_at
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_secs(),
            1_797_500_000
        );
    }

    #[test]
    fn thread_start_config_keeps_mcp_token_inside_json_config() {
        let entry = McpServerEntry {
            name: "flux".into(),
            command: "/Applications/Flux.app/Contents/MacOS/flux".into(),
            args: vec!["--mcp-bridge".into(), "/tmp/flux.sock".into()],
            env: vec![("FLUX_MCP_TOKEN".into(), "secret-token".into())],
        };
        let params = thread_start_params(&ThreadConfigParams {
            cwd: Path::new("/fixture/project"),
            ephemeral: false,
            model: Some("gpt-6.3-astra"),
            sandbox: "workspace-write",
            approval_policy: "on-request",
            developer_instructions: Some("Be concise."),
            mcp_server: Some(&entry),
            additional_dirs: &[PathBuf::from("/fixture/extra")],
            image_generation: false,
        });

        assert_eq!(params["approvalsReviewer"], "user");
        assert_eq!(
            params["config"]["mcp_servers.flux"]["env"]["FLUX_MCP_TOKEN"],
            "secret-token"
        );
        // Leaf paths only: a nested table would replace the user's whole table.
        assert_eq!(params["config"]["features.image_generation"], false);
        assert!(params["config"].get("features").is_none());
        assert!(params["config"].get("mcp_servers").is_none());
        assert_eq!(
            params["config"]["sandbox_workspace_write.writable_roots"][0],
            "/fixture/extra"
        );
        assert_eq!(params["developerInstructions"], "Be concise.");
    }
}
