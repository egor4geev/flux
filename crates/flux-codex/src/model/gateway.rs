//! Configuration for a user-selected Responses-compatible Codex provider.

use std::sync::OnceLock;

use flux_agent::{AgentError, AgentSettings};

const MARKER: &str = "--flux-custom-api";
const KEY_ENV: &str = "FLUX_CODEX_GATEWAY_KEY";
type KeyReader = fn(&str) -> Result<Option<String>, String>;
static KEY_READER: OnceLock<KeyReader> = OnceLock::new();

/// Set by the desktop host, which owns the encrypted credential store.
pub fn register_key_reader(reader: fn(&str) -> Result<Option<String>, String>) {
    let _ = KEY_READER.set(reader);
}

/// HTTPS endpoints or explicit loopback HTTP only. No credentials, query, fragment, escapes,
/// whitespace, or control characters. Accept an API base URL, not a completion operation.
pub fn valid_base_url(value: &str) -> bool {
    if value.is_empty() || value.len() > 2048 || value.bytes().any(|b| {
        !(b.is_ascii_alphanumeric() || b":/.-_~".contains(&b))
    }) {
        return false;
    }
    let (scheme, rest) = match value.split_once("://") {
        Some(parts) => parts,
        None => return false,
    };
    let host_port = rest.split('/').next().unwrap_or_default();
    let host = match host_port.split_once(':') {
        Some((host, port)) if port.parse::<u16>().is_ok_and(|port| port != 0) => host,
        Some(_) => return false,
        None => host_port,
    };
    !host.is_empty()
        && host.split('.').all(|label| !label.is_empty() && !label.starts_with('-') && !label.ends_with('-')
            && label.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-'))
        && (scheme == "https" || (scheme == "http" && matches!(host, "localhost" | "127.0.0.1")))
        && !value.trim_end_matches('/').ends_with("/responses")
        && !value.trim_end_matches('/').ends_with("/chat/completions")
}

fn custom<'a>(settings: &'a AgentSettings, field: &str) -> &'a str {
    settings.custom.get(field).and_then(serde_json::Value::as_str).unwrap_or_default()
}

pub(crate) fn configured(settings: &AgentSettings) -> bool {
    !custom(settings, "openai_base_url").trim().is_empty()
}

pub(crate) fn model(settings: &AgentSettings) -> Option<String> {
    let value = custom(settings, "openai_model").trim();
    (configured(settings) && !value.is_empty()).then(|| value.to_owned())
}

/// Internal marker is removed before spawning the CLI; only the secret reader knows the key.
pub(crate) fn app_server_args(settings: &AgentSettings, strip_extra: bool) -> Vec<String> {
    let mut args = vec!["app-server".into(), "--stdio".into()];
    if !strip_extra {
        args.extend(settings.extra_args.iter().cloned());
    }
    if configured(settings) {
        args.extend([MARKER.into(), custom(settings, "openai_base_url").trim().into(),
            custom(settings, "openai_model").trim().into()]);
    }
    args
}

fn provider_args(url: &str, model: &str) -> Vec<String> {
    let config = [
        "model_provider=\"flux_gateway\"".to_owned(),
        "model_providers.flux_gateway.name=\"Custom OpenAI API\"".into(),
        format!("model_providers.flux_gateway.base_url={}", serde_json::json!(url.trim_end_matches('/'))),
        format!("model_providers.flux_gateway.env_key=\"{KEY_ENV}\""),
        "model_providers.flux_gateway.wire_api=\"responses\"".into(),
        "model_providers.flux_gateway.requires_openai_auth=false".into(),
        "model_providers.flux_gateway.supports_websockets=false".into(),
        "shell_environment_policy.ignore_default_excludes=false".into(),
        format!("model={}", serde_json::json!(model)),
    ];
    config.into_iter().flat_map(|entry| ["-c".into(), entry]).collect()
}

pub(crate) fn prepare_launch(args: &[String]) -> Result<(Vec<String>, Option<String>), AgentError> {
    let markers: Vec<_> = args.iter().enumerate().filter(|(_, arg)| arg.as_str() == MARKER).map(|(index, _)| index).collect();
    if markers.is_empty() {
        return Ok((args.to_vec(), None));
    }
    let error = || AgentError::Other("Configure a valid custom API URL, model ID and saved API key in Agent Connections.".into());
    if markers.len() != 1 {
        return Err(error());
    }
    let i = markers[0];
    let url = args.get(i + 1).ok_or_else(error)?;
    let model = args.get(i + 2).ok_or_else(error)?;
    if !valid_base_url(url) || model.is_empty() || model.len() > 256 || model.chars().any(char::is_control) {
        return Err(error());
    }
    let reader = KEY_READER.get().ok_or_else(error)?;
    let key = reader(url).map_err(|_| error())?.filter(|key| !key.is_empty() && !key.chars().any(char::is_control)).ok_or_else(error)?;
    let mut output = args[..i].to_vec();
    output.extend_from_slice(&args[i + 3..]);
    // Last overrides win; do not allow user CLI arguments or private-session overrides to
    // replace the selected provider. The key is never included in arguments.
    output.extend(provider_args(url, model));
    Ok((output, Some(key)))
}

pub(crate) fn key_env() -> &'static str {
    KEY_ENV
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn https_and_loopback_are_allowed_without_embedded_credentials() {
        for url in ["https://api.openai.com/v1", "https://router.example:443/v1", "http://127.0.0.1:8080/v1"] {
            assert!(valid_base_url(url), "{url}");
        }
        for url in ["http://example.com/v1", "https://user:pass@example.com/v1", "https://x/v1?token=a", "https://x/v1/responses", "https://x/v1/chat/completions", "https://", "https://x\n/v1"] {
            assert!(!valid_base_url(url), "{url}");
        }
    }

    #[test]
    fn config_does_not_embed_key_or_use_chat_completions() {
        let args = provider_args("https://api.example/v1", "vendor/model");
        assert!(args.iter().any(|arg| arg == "model_providers.flux_gateway.wire_api=\"responses\""));
        assert!(args.iter().any(|arg| arg == "model_providers.flux_gateway.requires_openai_auth=false"));
        assert!(args.iter().any(|arg| arg == "model=\"vendor/model\""));
        assert!(prepare_launch(&[MARKER.into()]).is_err());
        let plain = vec!["app-server".into(), "--stdio".into()];
        assert_eq!(prepare_launch(&plain).unwrap(), (plain, None));
    }
}
