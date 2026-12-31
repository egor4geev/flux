use std::path::Path;

use flux_agent::session::{Pending, PendingKind};

use crate::model::cards::{file_name, is_run_card, run_title, short_path};
use flux_base::i18n::{tr, trf};
use flux_base::icons::IconName;

/// Max characters for a command rule snippet inside a permission option row.
const RULE_PREVIEW_CHARS: usize = 80;

/// A permission or an edit card's title in the words of the session's agent: «Run a command?»,
/// «Edit main.rs», «Gemini's plan» (also what the hub of remote work tells a plugin).
pub(crate) fn request_title_for(pending: &Pending, agent_name: &str) -> String {
    match &pending.kind {
        PendingKind::Edit(proposal) => {
            let name = file_name(&proposal.path);
            match (pending.tool.as_str(), &proposal.original) {
                ("Write", None) => trf("Create {0}", &[&name]),
                ("Write", Some(_)) => trf("Overwrite {0}", &[&name]),
                _ => trf("Edit {0}", &[&name]),
            }
        }
        PendingKind::Plan { .. } => trf("{0}'s plan", &[&agent_name]),
        PendingKind::Questions(_) => trf("{0} asks", &[&agent_name]),
        PendingKind::Tool => tool_title(pending).1,
    }
}

/// What a tool card asks: its icon and the question.
pub(crate) fn tool_title(pending: &Pending) -> (IconName, String) {
    let tool = pending.tool.as_str();
    if let Some((icon, question)) = run_title(tool) {
        return (icon, question.into());
    }
    match tool {
        crate::model::tools::REMOTE_PHOTO => {
            (IconName::Plug, tr("Send this photo to Flux Remote?").into())
        }
        "Bash" | "run_command" => (IconName::Terminal, tr("Run a command?").into()),
        "WebFetch" => (IconName::Globe, tr("Fetch a web page?").into()),
        "WebSearch" => (IconName::Globe, tr("Search the web?").into()),
        "Read" | "Glob" | "Grep" => (IconName::Search, tr("Read outside the project?").into()),
        "NotebookEdit" => (IconName::Pencil, tr("Edit a notebook?").into()),
        "Agent" | "Task" => (IconName::Agent, tr("Start a subagent?").into()),
        _ if tool.starts_with("mcp__") || tool.starts_with("mcp_") => {
            (IconName::Plug, trf("Use {0}?", &[&pending.display_name]))
        }
        _ => (IconName::Command, trf("Use {0}?", &[&pending.display_name])),
    }
}

/// What a tool card shows of the call: the code (the command, the URL, the path) and a note (the
/// command's description, the fetch's prompt) — the hub of remote work sends the code too.
pub(crate) fn tool_details(pending: &Pending, cwd: &Path) -> (Option<String>, Option<String>) {
    let input = &pending.input;
    let text = |key: &str| input[key].as_str().map(str::to_string);
    match pending.tool.as_str() {
        crate::model::tools::REMOTE_PHOTO => (pending.description.clone(), None),
        _ if is_run_card(pending) => (text("command"), pending.description.clone()),
        "Bash" => (text("command"), text("description")),
        "run_command" => {
            let command = text("CommandLine")
                .or_else(|| text("command"))
                .or_else(|| pending.description.clone());
            let note = text("toolSummary").filter(|summary| {
                !summary.is_empty() && command.as_deref() != Some(summary.as_str())
            });
            (command, note)
        }
        "WebFetch" => (text("url"), text("prompt")),
        "WebSearch" => (text("query"), None),
        "Read" => (text("file_path").map(|path| short_path(&path, cwd)), None),
        "Glob" | "Grep" => (
            text("pattern"),
            text("path").map(|path| short_path(&path, cwd)),
        ),
        "NotebookEdit" => (
            text("notebook_path").map(|path| short_path(&path, cwd)),
            None,
        ),
        "Agent" | "Task" => (text("description"), text("prompt")),
        _ => {
            let json = serde_json::to_string_pretty(input).unwrap_or_default();
            (
                (!json.is_empty() && json != "null" && json != "{}").then_some(json),
                pending.description.clone(),
            )
        }
    }
}

/// Collapses multi-line or overly long command rules into a compact single-line preview.
pub(in crate::model::cards) fn compact_preview(text: &str) -> String {
    let collapsed = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut chars = collapsed.chars();
    let head: String = chars.by_ref().take(RULE_PREVIEW_CHARS).collect();
    if chars.next().is_some() {
        format!("{head}…")
    } else {
        head
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn run_command_uses_command_box_without_duplicating_note() {
        let long_cmd = format!("python3 -c '{}'", "print(1); ".repeat(40));
        let pending = Pending {
            id: "req-1".into(),
            tool_use_id: "tu-1".into(),
            tool: "run_command".into(),
            display_name: "Command".into(),
            description: Some(long_cmd.clone()),
            input: json!({
                "CommandLine": long_cmd,
                "toolSummary": "Run Python check"
            }),
            kind: PendingKind::Tool,
            suggestions: Vec::new(),
            permission_options: Vec::new(),
            reason: None,
            blocked_path: None,
            from_agent: false,
            default_to_no: false,
            suppress_always_allow: false,
        };
        assert_eq!(tool_title(&pending).0, IconName::Terminal);
        let (code, note) = tool_details(&pending, Path::new("/tmp"));
        assert_eq!(code.as_deref(), Some(long_cmd.as_str()));
        assert_eq!(note.as_deref(), Some("Run Python check"));
        assert!(compact_preview(&long_cmd).chars().count() <= RULE_PREVIEW_CHARS + 1);
    }
}
