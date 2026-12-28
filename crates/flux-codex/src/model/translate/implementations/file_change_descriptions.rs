//! A file change described for its card and summarized for the turn.

use std::path::Path;

use flux_agent::{ToolCall, ToolState};
use serde_json::{Value, json};

use crate::diff::{FileChangeEntry, FileChangeKind};

pub(in crate::model::translate) fn describe_file_changes(
    changes: &[FileChangeEntry],
) -> (String, ToolCall, Value, String) {
    match changes {
        [single] => {
            let label = single
                .path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| single.path.display().to_string());
            match &single.kind {
                FileChangeKind::Add => (
                    "Write".into(),
                    ToolCall::Write {
                        path: single.path.clone(),
                        content: single.diff.clone(),
                    },
                    json!({ "file_path": single.path.to_string_lossy() }),
                    format!("Writing {label}"),
                ),
                FileChangeKind::Delete => (
                    "Edit".into(),
                    ToolCall::Edit {
                        path: single.path.clone(),
                        old: single.diff.clone(),
                        new: String::new(),
                        replace_all: false,
                    },
                    json!({ "file_path": single.path.to_string_lossy(), "delete": true }),
                    format!("Deleting {label}"),
                ),
                FileChangeKind::Update { move_path } => {
                    let target = move_path.as_ref().unwrap_or(&single.path).clone();
                    (
                        "Edit".into(),
                        ToolCall::Edit {
                            path: target.clone(),
                            old: String::new(),
                            new: single.diff.clone(),
                            replace_all: false,
                        },
                        json!({ "file_path": target.to_string_lossy() }),
                        format!("Editing {label}"),
                    )
                }
            }
        }
        many => {
            let count = many.len();
            let paths: Vec<String> = many
                .iter()
                .map(|c| c.path.to_string_lossy().into_owned())
                .collect();
            let title = if count == 0 {
                "Edit files".to_string()
            } else {
                format!("Edit {count} files")
            };
            (
                "Edit".into(),
                ToolCall::Other {
                    title: title.clone(),
                },
                json!({ "paths": paths }),
                title,
            )
        }
    }
}

pub(in crate::model::translate) fn summarize_file_changes(
    changes: &[FileChangeEntry],
    state: ToolState,
    cwd: Option<&Path>,
) -> String {
    if state == ToolState::Denied {
        return "Declined".to_string();
    }
    let shown = |path: &Path| {
        cwd.and_then(|cwd| path.strip_prefix(cwd).ok())
            .filter(|relative| !relative.as_os_str().is_empty())
            .map(|relative| relative.display().to_string().replace('\\', "/"))
            .unwrap_or_else(|| path.display().to_string())
    };
    changes
        .iter()
        .map(|change| match &change.kind {
            FileChangeKind::Add => format!("+ {}", shown(&change.path)),
            FileChangeKind::Delete => format!("- {}", shown(&change.path)),
            FileChangeKind::Update {
                move_path: Some(dest),
            } => format!("{} → {}", shown(&change.path), shown(dest)),
            FileChangeKind::Update { move_path: None } => format!("~ {}", shown(&change.path)),
        })
        .collect::<Vec<_>>()
        .join("\n")
}
