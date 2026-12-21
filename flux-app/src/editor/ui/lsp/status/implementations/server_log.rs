//! A server's log file path.

use std::path::{Path, PathBuf};

use crate::editor::lsp::ServerKey;

/// `<temp>/flux-lsp-logs/<server> (<project>).log`.
pub fn log_path(temp: &Path, key: &ServerKey) -> PathBuf {
    let clean = |text: &str| -> String {
        text.chars()
            // On Windows `\` too: the project's path must not make folders of the name.
            .map(|c| {
                if flux_platform::PathStyle::NATIVE.is_separator(c) || c == ':' {
                    '-'
                } else {
                    c
                }
            })
            .collect()
    };
    let project = key
        .root
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let name = if project.is_empty() {
        format!("{}.log", clean(&key.name))
    } else {
        format!("{} ({}).log", clean(&key.name), clean(&project))
    };
    temp.join("flux-lsp-logs").join(name)
}
