//! The params of the requests to the app-server.

use std::path::{Path, PathBuf};

use base64::Engine;
use flux_agent::UserInput;
use serde_json::{Map, Value, json};

use crate::model::protocol::ThreadConfigParams;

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

/// Params for an internal one-shot ephemeral utility thread (e.g. commit messages): strictly
/// read-only, no approvals, no MCP servers, no interactive user-input prompts.
pub fn ephemeral_ask_thread_start_params(cwd: &Path, model: Option<&str>) -> Value {
    thread_start_params(&ThreadConfigParams {
        cwd,
        ephemeral: true,
        model,
        sandbox: "read-only",
        approval_policy: "never",
        developer_instructions: Some(
            "Answer the prompt directly in plain text. Do not run tools or edit files.",
        ),
        mcp_server: None,
        additional_dirs: &[],
        image_generation: false,
        request_user_input_in_default_mode: false,
    })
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

/// The server of Flux's own tools.
const OWN_SERVER: &str = "flux";

/// How long Codex waits for one of Flux's tools: the user may be away while its card asks them. Its
/// own limit is 300 seconds (Codex CLI 0.178).
const TOOL_SECONDS: u64 = 3600;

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
        if entry.name == OWN_SERVER {
            server.insert("tool_timeout_sec".into(), json!(TOOL_SECONDS));
        }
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
    if cfg.request_user_input_in_default_mode {
        config.insert(
            "features.default_mode_request_user_input".into(),
            json!(true),
        );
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

#[cfg(test)]
mod tests {
    use super::*;
    use flux_agent::mcp_bridge::McpServerEntry;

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
            request_user_input_in_default_mode: true,
        });

        assert_eq!(params["approvalsReviewer"], "user");
        assert_eq!(
            params["config"]["mcp_servers.flux"]["env"]["FLUX_MCP_TOKEN"],
            "secret-token"
        );
        // The card of one of Flux's tools may wait for the user longer than Codex would.
        assert_eq!(
            params["config"]["mcp_servers.flux"]["tool_timeout_sec"],
            3600
        );
        // Leaf paths only: a nested table would replace the user's whole table.
        assert_eq!(params["config"]["features.image_generation"], false);
        assert_eq!(
            params["config"]["features.default_mode_request_user_input"],
            true
        );
        assert!(params["config"].get("features").is_none());
        assert!(params["config"].get("mcp_servers").is_none());
        assert_eq!(
            params["config"]["sandbox_workspace_write.writable_roots"][0],
            "/fixture/extra"
        );
        assert_eq!(params["developerInstructions"], "Be concise.");

        // Non-interactive / flow threads do not opt into default-mode interactive questions.
        let flow_params = thread_start_params(&ThreadConfigParams {
            cwd: Path::new("/fixture/project"),
            ephemeral: true,
            model: None,
            sandbox: "read-only",
            approval_policy: "untrusted",
            developer_instructions: None,
            mcp_server: None,
            additional_dirs: &[],
            image_generation: false,
            request_user_input_in_default_mode: false,
        });
        assert!(
            flow_params["config"]
                .get("features.default_mode_request_user_input")
                .is_none()
        );
    }
}
