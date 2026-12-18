//! What a session's process starts with besides its arguments: the proxy variables and the
//! file of the system prompt addition.

use flux_agent::config::ProxyConfig;

pub(in crate::model::factory) fn proxy_env(proxy: &ProxyConfig) -> Vec<(String, String)> {
    match proxy {
        ProxyConfig::System => Vec::new(),
        ProxyConfig::Custom(url) => {
            let url = url.trim();
            if url.is_empty() {
                Vec::new()
            } else {
                vec![
                    ("HTTPS_PROXY".into(), url.to_string()),
                    ("HTTP_PROXY".into(), url.to_string()),
                    ("ALL_PROXY".into(), url.to_string()),
                ]
            }
        }
        ProxyConfig::Direct => vec![
            ("HTTPS_PROXY".into(), String::new()),
            ("https_proxy".into(), String::new()),
            ("HTTP_PROXY".into(), String::new()),
            ("http_proxy".into(), String::new()),
            ("ALL_PROXY".into(), String::new()),
            ("all_proxy".into(), String::new()),
        ],
    }
}

/// Writes a session's system prompt addition to a file the CLI reads
/// (`--append-system-prompt-file`: a long text doesn't fit a Windows command line), one per
/// session id, rewritten at each start.
pub(in crate::model::factory) fn system_prompt_file(
    session_id: Option<&str>,
    text: &str,
) -> std::io::Result<std::path::PathBuf> {
    let dir = std::env::temp_dir().join("flux-system-prompts");
    std::fs::create_dir_all(&dir)?;
    let name: String = session_id
        .unwrap_or("session")
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
        .collect();
    let path = dir.join(format!("{name}.md"));
    std::fs::write(&path, text)?;
    Ok(path)
}
