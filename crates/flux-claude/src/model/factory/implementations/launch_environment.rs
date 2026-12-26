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

/// Keep the file alive until the process exits, including resumes and failed initializations.
/// An explicitly supplied CLI addition belongs to the user and takes precedence.
pub(in crate::model::factory) fn system_prompt_file(
    text: Option<&str>,
    extra: &[String],
) -> std::io::Result<Option<tempfile::TempPath>> {
    let Some(text) = text.filter(|s| !s.trim().is_empty()) else {
        return Ok(None);
    };
    if extra.iter().any(|arg| {
        matches!(
            arg.split('=').next(),
            Some("--append-system-prompt" | "--append-system-prompt-file")
        )
    }) {
        return Ok(None);
    }
    use std::io::Write;
    let mut file = tempfile::Builder::new()
        .prefix("flux-instructions-")
        .suffix(".md")
        .tempfile()?;
    file.write_all(text.as_bytes())?;
    Ok(Some(file.into_temp_path()))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn prompt_is_private_to_one_launch_and_explicit_additions_win() {
        let first = system_prompt_file(Some("one"), &[]).unwrap().unwrap();
        let other = system_prompt_file(Some("two"), &[]).unwrap().unwrap();
        let path = first.to_path_buf();
        assert_ne!(other.to_path_buf(), path);
        drop(first);
        assert!(!path.exists());
        assert_eq!(std::fs::read_to_string(other).unwrap(), "two");
        for arg in [
            "--append-system-prompt",
            "--append-system-prompt-file=rules.md",
        ] {
            assert!(
                system_prompt_file(Some("one"), &[arg.into()])
                    .unwrap()
                    .is_none()
            );
        }
    }
}
