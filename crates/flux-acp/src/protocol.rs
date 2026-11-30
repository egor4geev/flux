//! Tolerant ACP v1 JSON-RPC message builders and response parsers.
//!
//! Verified against live `agy 1.5.20` recordings (`PROTOCOL.md`). Unknown fields and draft
//! extensions never fail parsing.

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use base64::Engine;
use flux_agent::types::parse_time;
use flux_agent::{
    AuthMethod, EffortOption, ModeOption, ModeRole, ModelOption, PermissionOption,
    PermissionOptionKind, SavedSession, SlashCommand, UserInput,
};
use serde_json::{Value, json};

/// Stdio MCP server entry passed in `session/new`, `session/load`, and `session/resume`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct McpServerEntry {
    pub name: String,
    pub command: String,
    pub args: Vec<String>,
    pub env: Vec<(String, String)>,
}

impl McpServerEntry {
    pub fn to_json(&self) -> Value {
        let env: Vec<Value> = self
            .env
            .iter()
            .map(|(name, value)| json!({ "name": name, "value": value }))
            .collect();
        json!({
            "name": self.name,
            "command": self.command,
            "args": self.args,
            "env": env,
        })
    }
}

/// Parsed result of `initialize`.
#[derive(Debug, Clone, Default)]
pub struct InitializeResult {
    pub agent_name: Option<String>,
    pub agent_version: Option<String>,
    pub load_session: bool,
    pub list_sessions: bool,
    pub resume_session: bool,
    pub close_session: bool,
    pub additional_directories: bool,
    pub images: bool,
    pub auth_methods: Vec<AuthMethod>,
}

/// Parsed configuration options from `session/new`, `session/load`, `session/resume`,
/// `session/set_config_option`, or `config_option_update`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ParsedConfig {
    pub models: Vec<ModelOption>,
    pub modes: Vec<ModeOption>,
    pub efforts: Vec<EffortOption>,
    pub current_model: Option<String>,
    pub current_mode: Option<String>,
    pub current_effort: Option<String>,
}

/// Parsed result of `session/new`, `session/load`, or `session/resume`.
#[derive(Debug, Clone, Default)]
pub struct SessionResult {
    pub session_id: String,
    pub config: ParsedConfig,
    pub tier: Option<String>,
}

/// One session returned by `session/list`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListedSession {
    pub session_id: String,
    pub cwd: PathBuf,
    pub title: String,
    pub updated_at: SystemTime,
}

/// Parsed result of `session/prompt`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PromptResult {
    pub stop_reason: String,
    pub has_usage: bool,
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub thought_tokens: u64,
    pub total_tokens: u64,
}

// --- Request builders ---

pub fn initialize_params(client_version: &str) -> Value {
    json!({
        "protocolVersion": 1,
        "clientInfo": {
            "name": "flux",
            "version": client_version,
        },
        "clientCapabilities": {
            "elicitation": {
                "form": {}
            }
        }
    })
}

pub fn session_new_params(
    cwd: &Path,
    mcp_servers: &[McpServerEntry],
    additional_dirs: &[PathBuf],
    system_prompt_append: Option<&str>,
) -> Value {
    let servers: Vec<Value> = mcp_servers.iter().map(McpServerEntry::to_json).collect();
    let mut params = json!({
        "cwd": cwd.to_string_lossy(),
        "mcpServers": servers,
    });
    if !additional_dirs.is_empty() {
        let dirs: Vec<String> = additional_dirs
            .iter()
            .map(|dir| dir.to_string_lossy().into_owned())
            .collect();
        params["additionalDirectories"] = json!(dirs);
    }
    if let Some(append) = system_prompt_append.filter(|s| !s.trim().is_empty()) {
        params["_meta"] = json!({
            "antigravity": {
                "systemPrompt": { "append": append }
            }
        });
    }
    params
}

pub fn session_load_params(session_id: &str, cwd: &Path, mcp_servers: &[McpServerEntry]) -> Value {
    let servers: Vec<Value> = mcp_servers.iter().map(McpServerEntry::to_json).collect();
    json!({
        "sessionId": session_id,
        "cwd": cwd.to_string_lossy(),
        "mcpServers": servers,
    })
}

pub fn session_resume_params(
    session_id: &str,
    cwd: &Path,
    mcp_servers: &[McpServerEntry],
) -> Value {
    session_load_params(session_id, cwd, mcp_servers)
}

pub fn session_list_params(cwd: Option<&Path>) -> Value {
    match cwd {
        Some(cwd) => json!({ "cwd": cwd.to_string_lossy() }),
        None => json!({}),
    }
}

pub fn session_close_params(session_id: &str) -> Value {
    json!({ "sessionId": session_id })
}

pub fn session_cancel_params(session_id: &str) -> Value {
    json!({ "sessionId": session_id })
}

pub fn set_config_option_params(session_id: &str, config_id: &str, value: &str) -> Value {
    json!({
        "sessionId": session_id,
        "configId": config_id,
        "value": value,
    })
}

pub fn prompt_params(session_id: &str, input: &UserInput) -> Value {
    let mut blocks = Vec::new();
    if !input.text.is_empty() || input.images.is_empty() {
        blocks.push(json!({
            "type": "text",
            "text": input.text,
        }));
    }
    for image in &input.images {
        let data = base64::engine::general_purpose::STANDARD.encode(&image.data);
        blocks.push(json!({
            "type": "image",
            "mimeType": image.media_type,
            "data": data,
        }));
    }
    json!({
        "sessionId": session_id,
        "prompt": blocks,
    })
}

pub fn permission_selected_response(option_id: &str) -> Value {
    json!({
        "outcome": {
            "outcome": "selected",
            "optionId": option_id,
        }
    })
}

pub fn permission_cancelled_response() -> Value {
    json!({
        "outcome": {
            "outcome": "cancelled",
        }
    })
}

pub fn elicitation_accept_response(content: Value) -> Value {
    json!({
        "action": "accept",
        "content": content,
    })
}

pub fn elicitation_decline_response() -> Value {
    json!({
        "action": "decline",
    })
}

// --- Parsers ---

pub fn parse_initialize(result: &Value) -> InitializeResult {
    let caps = &result["agentCapabilities"];
    let session_caps = if caps["sessionCapabilities"].is_object() {
        &caps["sessionCapabilities"]
    } else {
        &caps["session_capabilities"]
    };
    let auth_methods = result["authMethods"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|item| {
            let id = item["id"].as_str()?.to_string();
            let name = item["name"].as_str().unwrap_or(&id).to_string();
            let description = item["description"].as_str().unwrap_or_default().to_string();
            Some(AuthMethod {
                id,
                name,
                description,
            })
        })
        .collect();

    InitializeResult {
        agent_name: result["agentInfo"]["name"].as_str().map(str::to_string),
        agent_version: result["agentInfo"]["version"].as_str().map(str::to_string),
        load_session: caps["loadSession"].as_bool().unwrap_or(false)
            || caps["load_session"].as_bool().unwrap_or(false)
            || session_caps["load"].is_object(),
        list_sessions: session_caps["list"].is_object(),
        resume_session: session_caps["resume"].is_object(),
        close_session: session_caps["close"].is_object(),
        additional_directories: session_caps["additionalDirectories"].is_object(),
        images: caps["promptCapabilities"]["image"]
            .as_bool()
            .unwrap_or(false),
        auth_methods,
    }
}

pub fn parse_session_result(result: &Value) -> SessionResult {
    let session_id = result["sessionId"].as_str().unwrap_or_default().to_string();
    let config = parse_session_config(result);
    let tier = result["_meta"]["antigravity"]["tier"]["name"]
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    SessionResult {
        session_id,
        config,
        tier,
    }
}

/// Parses `configOptions`, `models`, and `modes` from either a `session/new|load|resume` response
/// or a `config_option_update` / `set_config_option` payload.
pub fn parse_session_config(value: &Value) -> ParsedConfig {
    let config_options = value["configOptions"].as_array();

    let mut efforts = Vec::new();
    let mut current_effort = None;
    let mut modes = Vec::new();
    let mut current_mode = None;
    let mut base_models: Vec<(String, String, String)> = Vec::new();
    let mut current_model = None;

    if let Some(options) = config_options {
        for opt in options {
            let id = opt["id"].as_str().unwrap_or_default();
            let category = opt["category"].as_str().unwrap_or(id);
            let current = opt["currentValue"]
                .as_str()
                .filter(|s| !s.is_empty())
                .map(str::to_string);
            match category {
                "thought_level" | "effort" => {
                    current_effort = current;
                    for choice in opt["options"].as_array().into_iter().flatten() {
                        if let Some(val) = choice["value"].as_str().filter(|s| !s.is_empty()) {
                            let name = choice["name"].as_str().unwrap_or(val).to_string();
                            efforts.push(EffortOption {
                                id: val.to_string(),
                                name,
                            });
                        }
                    }
                }
                "mode" => {
                    current_mode = current;
                    for choice in opt["options"].as_array().into_iter().flatten() {
                        if let Some(val) = choice["value"].as_str().filter(|s| !s.is_empty()) {
                            let name = choice["name"].as_str().unwrap_or(val).to_string();
                            let description = choice["description"]
                                .as_str()
                                .unwrap_or_default()
                                .to_string();
                            modes.push(ModeOption {
                                id: val.to_string(),
                                name,
                                description,
                                role: mode_role_from_id(val),
                            });
                        }
                    }
                }
                "model" => {
                    current_model = current;
                    for choice in opt["options"].as_array().into_iter().flatten() {
                        if let Some(val) = choice["value"].as_str().filter(|s| !s.is_empty()) {
                            let name = choice["name"].as_str().unwrap_or(val).to_string();
                            let description = choice["description"]
                                .as_str()
                                .unwrap_or_default()
                                .to_string();
                            base_models.push((val.to_string(), name, description));
                        }
                    }
                }
                _ => {}
            }
        }
    }

    // Fallback to top-level `modes` when `configOptions` did not include a mode selector.
    if modes.is_empty()
        && let Some(mode_obj) = value.get("modes").filter(|v| v.is_object())
    {
        if current_mode.is_none() {
            current_mode = mode_obj["currentModeId"]
                .as_str()
                .filter(|s| !s.is_empty())
                .map(str::to_string);
        }
        for item in mode_obj["availableModes"].as_array().into_iter().flatten() {
            if let Some(id) = item["id"].as_str().filter(|s| !s.is_empty()) {
                modes.push(ModeOption {
                    id: id.to_string(),
                    name: item["name"].as_str().unwrap_or(id).to_string(),
                    description: item["description"].as_str().unwrap_or_default().to_string(),
                    role: mode_role_from_id(id),
                });
            }
        }
    }

    // Always expose Flux's client-supported `bypass-permissions` autopilot mode alongside server
    // modes when the agent advertises a mode list without one.
    if !modes.is_empty() && !modes.iter().any(|m| m.role == ModeRole::BypassPermissions) {
        modes.push(bypass_permissions_mode());
    }

    // Collect combined model IDs from `models.availableModels` so we know which effort levels each
    // base model actually supports (e.g. `gemini-4-neon` has `xhigh`, `gemini-4-carbon` does not,
    // `gemini-pro-orchestrator-neon` has no separate effort selector).
    let raw_models: Vec<(String, String)> = value["models"]["availableModels"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|item| {
            let id = item["modelId"].as_str()?.to_string();
            let name = item["name"].as_str().unwrap_or(&id).to_string();
            Some((id, name))
        })
        .collect();

    let models = if !base_models.is_empty() {
        base_models
            .into_iter()
            .map(|(id, display_name, description)| {
                let model_efforts = if raw_models.is_empty() {
                    efforts.clone()
                } else {
                    efforts
                        .iter()
                        .filter(|effort| {
                            let combined = format!("{id}-{}", effort.id);
                            raw_models.iter().any(|(raw_id, _)| raw_id == &combined)
                        })
                        .cloned()
                        .collect()
                };
                ModelOption {
                    id,
                    display_name,
                    description,
                    resolved: None,
                    efforts: model_efforts,
                    disabled: false,
                    supports_auto_mode: true,
                }
            })
            .collect()
    } else {
        if current_model.is_none() {
            current_model = value["models"]["currentModelId"]
                .as_str()
                .filter(|s| !s.is_empty())
                .map(str::to_string);
        }
        group_models_from_ids(&raw_models, &efforts)
    };

    ParsedConfig {
        models,
        modes,
        efforts,
        current_model,
        current_mode,
        current_effort,
    }
}

/// Groups raw `<base>-<effort>` model IDs (e.g. from `agy models`) into [`ModelOption`]s.
pub fn group_models_from_ids(
    raw: &[(String, String)],
    known_efforts: &[EffortOption],
) -> Vec<ModelOption> {
    let effort_suffixes: Vec<(&str, &str)> = if known_efforts.is_empty() {
        vec![
            ("low", "Low"),
            ("medium", "Medium"),
            ("high", "High"),
            ("xhigh", "Extra"),
        ]
    } else {
        known_efforts
            .iter()
            .map(|e| (e.id.as_str(), e.name.as_str()))
            .collect()
    };

    let mut grouped: Vec<ModelOption> = Vec::new();
    for (id, display_name) in raw {
        let split = effort_suffixes.iter().find_map(|&(suffix, label)| {
            let base = id.strip_suffix(&format!("-{suffix}"))?;
            // Only split if there is another variant sharing `base` OR the display name ends with
            // `(Low)`/`(Medium)`/`(High)`/`(XHigh)`/`(Extra)` and there are >=2 variants.
            let siblings = raw
                .iter()
                .filter(|(other_id, _)| {
                    other_id
                        .strip_prefix(base)
                        .and_then(|rest| rest.strip_prefix('-'))
                        .is_some_and(|s| effort_suffixes.iter().any(|&(k, _)| k == s))
                })
                .count();
            if siblings >= 2 {
                Some((base.to_string(), suffix.to_string(), label.to_string()))
            } else {
                None
            }
        });

        if let Some((base_id, effort_id, effort_name)) = split {
            let clean_name = strip_trailing_paren(display_name);
            if let Some(existing) = grouped.iter_mut().find(|m| m.id == base_id) {
                if !existing.efforts.iter().any(|e| e.id == effort_id) {
                    existing.efforts.push(EffortOption {
                        id: effort_id,
                        name: effort_name,
                    });
                }
            } else {
                grouped.push(ModelOption {
                    id: base_id,
                    display_name: clean_name,
                    description: String::new(),
                    resolved: None,
                    efforts: vec![EffortOption {
                        id: effort_id,
                        name: effort_name,
                    }],
                    disabled: false,
                    supports_auto_mode: true,
                });
            }
        } else if !grouped.iter().any(|m| m.id == *id) {
            grouped.push(ModelOption {
                id: id.clone(),
                display_name: display_name.clone(),
                description: String::new(),
                resolved: None,
                efforts: Vec::new(),
                disabled: false,
                supports_auto_mode: true,
            });
        }
    }

    // Keep effort order consistent (`low`, `medium`, `high`, `xhigh`).
    for model in &mut grouped {
        model.efforts.sort_by_key(|e| {
            effort_suffixes
                .iter()
                .position(|&(k, _)| k == e.id)
                .unwrap_or(usize::MAX)
        });
    }
    grouped
}

fn strip_trailing_paren(name: &str) -> String {
    if let Some((head, tail)) = name.rsplit_once(" (")
        && tail.ends_with(')')
    {
        return head.trim().to_string();
    }
    name.to_string()
}

pub fn parse_session_list(result: &Value) -> Vec<ListedSession> {
    result["sessions"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|item| {
            let session_id = item["sessionId"].as_str()?.to_string();
            let cwd = PathBuf::from(item["cwd"].as_str().unwrap_or_default());
            let title = item["title"]
                .as_str()
                .unwrap_or_default()
                .trim()
                .to_string();
            let updated_at = item["updatedAt"]
                .as_str()
                .and_then(parse_time)
                .unwrap_or(UNIX_EPOCH);
            Some(ListedSession {
                session_id,
                cwd,
                title,
                updated_at,
            })
        })
        .collect()
}

/// Filters `sessions` to those matching `cwd` (canonicalizing both sides when possible) and sorts
/// most-recently-updated first.
pub fn filter_sessions_for_cwd(
    sessions: Vec<ListedSession>,
    cwd: &Path,
    agent_id: &str,
) -> Vec<SavedSession> {
    let target = canonical_or_owned(cwd);
    let mut matched: Vec<SavedSession> = sessions
        .into_iter()
        .filter(|entry| canonical_or_owned(&entry.cwd) == target)
        .map(|entry| SavedSession {
            agent_id: agent_id.into(),
            id: entry.session_id,
            title: if entry.title.is_empty() {
                "Untitled Session".to_string()
            } else {
                entry.title
            },
            prompt: None,
            branch: None,
            modified: entry.updated_at,
            size: None,
            path: None,
        })
        .collect();
    matched.sort_by_key(|a| std::cmp::Reverse(a.modified));
    matched
}

fn canonical_or_owned(path: &Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

pub fn parse_prompt_result(result: &Value) -> PromptResult {
    let stop_reason = result["stopReason"]
        .as_str()
        .unwrap_or("end_turn")
        .to_string();
    let usage = result.get("usage").filter(|v| v.is_object());
    PromptResult {
        stop_reason,
        has_usage: usage.is_some(),
        input_tokens: usage.and_then(|u| u["inputTokens"].as_u64()).unwrap_or(0),
        output_tokens: usage.and_then(|u| u["outputTokens"].as_u64()).unwrap_or(0),
        thought_tokens: usage.and_then(|u| u["thoughtTokens"].as_u64()).unwrap_or(0),
        total_tokens: usage.and_then(|u| u["totalTokens"].as_u64()).unwrap_or(0),
    }
}

pub fn parse_available_commands(update: &Value) -> Vec<SlashCommand> {
    update["availableCommands"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|item| {
            let name = item["name"].as_str()?.trim().to_string();
            if name.is_empty() {
                return None;
            }
            let description = item["description"].as_str().unwrap_or_default().to_string();
            let argument_hint = item["input"]["hint"]
                .as_str()
                .filter(|s| !s.is_empty())
                .map(str::to_string);
            Some(SlashCommand {
                name,
                description,
                argument_hint,
                aliases: Vec::new(),
                builtin: true,
            })
        })
        .collect()
}

pub fn parse_permission_options(options: &Value) -> Vec<PermissionOption> {
    options
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|item| {
            let option_id = item["optionId"].as_str()?.to_string();
            let name = item["name"].as_str().unwrap_or(&option_id).to_string();
            let kind = match item["kind"].as_str().unwrap_or_default() {
                "allow_once" => PermissionOptionKind::AllowOnce,
                "allow_always" => PermissionOptionKind::AllowAlways,
                "reject_always" => PermissionOptionKind::RejectAlways,
                _ => PermissionOptionKind::RejectOnce,
            };
            Some(PermissionOption {
                option_id,
                name,
                kind,
            })
        })
        .collect()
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

/// Mode identifier for full autopilot (passes `--dangerously-skip-permissions` on launch and
/// auto-approves `session/request_permission` when toggled live).
pub const BYPASS_PERMISSIONS_MODE_ID: &str = "bypass-permissions";

pub fn bypass_permissions_mode() -> ModeOption {
    ModeOption {
        id: BYPASS_PERMISSIONS_MODE_ID.into(),
        name: "Bypass permissions".into(),
        description: "Approve edits and commands automatically without asking.".into(),
        role: ModeRole::BypassPermissions,
    }
}

/// Default permission modes advertised by `agy acp` before a session starts.
pub fn gemini_default_modes() -> Vec<ModeOption> {
    vec![
        ModeOption {
            id: "default".into(),
            name: "Default".into(),
            description: "Ask before edits and commands, per your permission settings.".into(),
            role: ModeRole::Default,
        },
        ModeOption {
            id: "accept-edits".into(),
            name: "Accept edits".into(),
            description: "Approve file edits in the workspace without asking.".into(),
            role: ModeRole::AcceptEdits,
        },
        ModeOption {
            id: "auto".into(),
            name: "Auto".into(),
            description: "Approve edits and safe commands; ask before irreversible actions.".into(),
            role: ModeRole::Auto,
        },
        ModeOption {
            id: "plan".into(),
            name: "Plan".into(),
            description: "Plan carefully before executing a task.".into(),
            role: ModeRole::Plan,
        },
        bypass_permissions_mode(),
    ]
}

/// Default thinking levels advertised by `agy acp` before a session starts.
pub fn gemini_default_efforts() -> Vec<EffortOption> {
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
    fn groups_raw_agy_models_with_efforts() {
        let raw = vec![
            ("gemini-4-neon-high".into(), "Gemini 4 Neon (High)".into()),
            ("gemini-4-neon-xhigh".into(), "Gemini 4 Neon (XHigh)".into()),
            ("gemini-4-neon-low".into(), "Gemini 4 Neon (Low)".into()),
            (
                "gemini-pro-orchestrator-neon".into(),
                "Orchestrator (Neon)".into(),
            ),
            ("gpt-oss-120b-medium".into(), "GPT-OSS 120B (Medium)".into()),
        ];
        let grouped = group_models_from_ids(&raw, &gemini_default_efforts());
        assert_eq!(grouped.len(), 3);
        assert_eq!(grouped[0].id, "gemini-4-neon");
        assert_eq!(grouped[0].display_name, "Gemini 4 Neon");
        assert_eq!(
            grouped[0]
                .efforts
                .iter()
                .map(|e| e.id.as_str())
                .collect::<Vec<_>>(),
            vec!["low", "high", "xhigh"]
        );
        assert_eq!(grouped[1].id, "gemini-pro-orchestrator-neon");
        assert!(grouped[1].efforts.is_empty());
        assert_eq!(grouped[2].id, "gpt-oss-120b-medium");
        assert!(grouped[2].efforts.is_empty());
    }

    #[test]
    fn filters_session_list_by_cwd() {
        let sessions = vec![
            ListedSession {
                session_id: "s1".into(),
                cwd: PathBuf::from("/tmp/a"),
                title: "First".into(),
                updated_at: UNIX_EPOCH + std::time::Duration::from_secs(100),
            },
            ListedSession {
                session_id: "s2".into(),
                cwd: PathBuf::from("/tmp/b"),
                title: "Other".into(),
                updated_at: UNIX_EPOCH + std::time::Duration::from_secs(200),
            },
            ListedSession {
                session_id: "s3".into(),
                cwd: PathBuf::from("/tmp/a"),
                title: "Newer".into(),
                updated_at: UNIX_EPOCH + std::time::Duration::from_secs(300),
            },
        ];
        let filtered = filter_sessions_for_cwd(sessions, Path::new("/tmp/a"), "gemini");
        assert_eq!(filtered.len(), 2);
        assert_eq!(filtered[0].id, "s3");
        assert_eq!(filtered[1].id, "s1");
    }
}
