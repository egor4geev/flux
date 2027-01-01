use std::path::Path;

use flux_agent::{ToolCall, ToolEntry, ToolState};
use gpui::SharedString;
use serde_json::Value;

use super::run_steps::run_summary;
use crate::model::transcript::{
    ToolSummary, compact_json, first_changed_line, first_line, patch_counts, relative,
};
use flux_base::i18n::{tr, trf, trn};
use flux_base::icons::{IconName, IconSource};

pub(crate) fn tool_summary(
    tool: &ToolEntry,
    root: &Path,
    tasks: &[flux_agent::TaskItem],
) -> ToolSummary {
    if let Some(said) = run_summary(tool) {
        return said;
    }
    let structured = tool
        .result
        .as_ref()
        .and_then(|result| result.structured.as_ref());
    let summary = |icon, title: &str, detail: String| ToolSummary {
        icon,
        title: title.to_string().into(),
        detail,
        code: false,
        meta: None,
        line: None,
    };
    match &tool.call {
        ToolCall::Read {
            path,
            offset,
            limit,
        } => {
            let file = structured.map(|result| &result["file"]);
            let start = file
                .and_then(|file| file["startLine"].as_u64())
                .or(*offset)
                .map(|line| line.max(1) as usize);
            let count = file
                .and_then(|file| file["numLines"].as_u64())
                .or(*limit)
                .map(|count| count as usize);
            let total = file.and_then(|file| file["totalLines"].as_u64());
            let meta = match (start, count, total) {
                (Some(start), Some(count), Some(total)) if count as u64 >= total && start == 1 => {
                    Some(trn(count, "{n} line", "{n} lines"))
                }
                (Some(start), Some(count), _) if count > 0 => {
                    Some(trf("lines {0}–{1}", &[&start, &(start + count - 1)]))
                }
                _ => None,
            };
            ToolSummary {
                meta,
                line: start.map(|start| start - 1),
                ..summary(IconName::File, "Read", relative(path, root))
            }
        }
        ToolCall::Edit { path, .. } => {
            let first = structured.and_then(first_changed_line);
            ToolSummary {
                meta: structured
                    .and_then(patch_counts)
                    .map(|(added, removed)| counts(added, removed)),
                line: first,
                ..summary(IconName::Pencil, "Edit", relative(path, root))
            }
        }
        ToolCall::Write { path, content } => {
            let created = structured.is_some_and(|result| result["type"] == "create");
            let meta = match structured.and_then(patch_counts) {
                Some((added, removed)) if !created && (added > 0 || removed > 0) => {
                    Some(counts(added, removed))
                }
                _ if tool.state == ToolState::Done => Some(trn(
                    content.lines().count(),
                    "new file · {n} line",
                    "new file · {n} lines",
                )),
                _ => None,
            };
            ToolSummary {
                meta,
                ..summary(IconName::FilePlus, "Write", relative(path, root))
            }
        }
        ToolCall::NotebookEdit { path } => {
            summary(IconName::Pencil, "NotebookEdit", relative(path, root))
        }
        ToolCall::Command {
            command,
            description,
            background,
        } => ToolSummary {
            code: true,
            meta: background
                .then(|| tr("in the background").to_string())
                .or_else(|| {
                    description
                        .as_ref()
                        .filter(|_| command.contains('\n'))
                        .cloned()
                }),
            ..summary(IconName::Terminal, "Bash", first_line(command))
        },
        ToolCall::Search { pattern, path } => ToolSummary {
            code: true,
            meta: path.as_ref().map(|path| relative(Path::new(path), root)),
            ..summary(IconName::Search, "Grep", pattern.clone())
        },
        ToolCall::Glob { pattern } => ToolSummary {
            code: true,
            ..summary(IconName::Search, "Glob", pattern.clone())
        },
        ToolCall::WebFetch { url } => summary(IconName::Globe, "Fetch", url.clone()),
        ToolCall::WebSearch { query } => summary(IconName::Globe, "Web Search", query.clone()),
        ToolCall::Subagent {
            description,
            subagent_type,
            background,
            ..
        } => ToolSummary {
            meta: if *background {
                Some(tr("in the background").to_string())
            } else {
                subagent_type
                    .clone()
                    .filter(|kind| kind != "general-purpose")
            },
            ..summary(IconName::Agent, tr("Agent"), description.clone())
        },
        ToolCall::TaskCreate { subject } => {
            summary(IconName::Checklist, tr("Task"), subject.clone())
        }
        ToolCall::TaskUpdate { task_id, status } => {
            let status = match status.as_deref() {
                Some("in_progress") => tr("in progress").to_string(),
                Some("completed") => tr("done").to_string(),
                Some("deleted") => tr("deleted").to_string(),
                Some(other) => other.to_string(),
                None => tr("updated").to_string(),
            };
            let task = tasks
                .iter()
                .find(|task| &task.id == task_id)
                .map_or_else(|| format!("#{task_id}"), |task| task.subject.clone());
            summary(
                IconName::Checklist,
                tr("Task"),
                format!("{task} · {status}"),
            )
        }
        ToolCall::TodoWrite { todos } => summary(
            IconName::Checklist,
            tr("Tasks"),
            trn(todos.len(), "{n} task", "{n} tasks"),
        ),
        ToolCall::AskUserQuestion { questions } => {
            let answer = structured
                .and_then(|result| result["answers"].as_object())
                .and_then(|answers| answers.values().next())
                .and_then(Value::as_str)
                .map(str::to_string);
            ToolSummary {
                meta: answer,
                ..summary(
                    IconName::Question,
                    tr("Question"),
                    questions
                        .first()
                        .map(|question| question.question.clone())
                        .unwrap_or_default(),
                )
            }
        }
        ToolCall::ExitPlanMode { .. } => summary(IconName::Plan, tr("Plan"), String::new()),
        ToolCall::EnterPlanMode => summary(IconName::Plan, tr("Plan mode"), String::new()),
        ToolCall::Skill { name } => summary(IconName::Sparkle, "Skill", name.clone()),
        ToolCall::Mcp { server, tool: name } => ToolSummary {
            meta: Some(server.clone()),
            ..summary(IconName::Plug, name, compact_json(&tool.input, 120))
        },
        ToolCall::ImageGeneration { prompt, .. } => {
            summary(IconName::Sparkle, tr("Image generation"), prompt.clone())
        }
        ToolCall::Other { title } => match edited_paths(tool) {
            Some(paths) => edited_summary(&paths, root),
            None => ToolSummary {
                code: true,
                ..summary(
                    IconName::Command,
                    if title.is_empty() { &tool.name } else { title },
                    compact_json(&tool.input, 120),
                )
            },
        },
    }
}

/// The files of a step that edits several at once: `Edit` with `{"paths": [...]}` (ChatGPT's
/// `fileChange` of more than one file, `flux_codex::translate`).
pub(super) fn edited_paths(tool: &ToolEntry) -> Option<Vec<&str>> {
    if tool.name != "Edit" {
        return None;
    }
    let paths: Vec<&str> = tool
        .input
        .get("paths")?
        .as_array()?
        .iter()
        .filter_map(Value::as_str)
        .collect();
    (!paths.is_empty()).then_some(paths)
}

/// One step that edits several files: their names, not its JSON.
fn edited_summary(paths: &[&str], root: &Path) -> ToolSummary {
    let names = paths.iter().map(|path| relative(Path::new(path), root));
    ToolSummary {
        icon: IconName::Pencil,
        title: "Edit".into(),
        detail: names.collect::<Vec<_>>().join(", "),
        code: false,
        meta: Some(trn(paths.len(), "{n} file", "{n} files")),
        line: None,
    }
}

/// A plugin's step (API 0.5): the plugin's line once it answered (its tool's title until then),
/// its detail dim on the right.
pub(crate) fn plugin_summary(
    plugin: &crate::api::PluginTool,
    output: Option<&crate::api::StepOutput>,
) -> ToolSummary {
    ToolSummary {
        icon: IconName::Plug,
        title: output
            .and_then(|output| output.summary.clone())
            .map_or_else(|| plugin.title.clone(), SharedString::from),
        detail: String::new(),
        code: false,
        meta: output.and_then(|output| output.detail.clone()),
        line: None,
    }
}

/// A plugin's icon for its steps; none — the plug.
pub(crate) fn plugin_icon(plugin: Option<&crate::api::PluginTool>) -> IconSource {
    match plugin.and_then(|plugin| plugin.icon.clone()) {
        Some(path) => IconSource::Asset(path),
        None => IconSource::Builtin(IconName::Plug),
    }
}

/// The group of a plugin's steps in the chat: "FluxGram · 3 steps".
pub(crate) fn plugin_group_title(plugin_name: &str, steps: usize) -> String {
    format!("{plugin_name} · {}", trn(steps, "{n} step", "{n} steps"))
}

/// A tool's name as the activity line says it ("Running Bash…").
pub(crate) fn tool_display_name(name: &str) -> String {
    match name {
        "WebFetch" => "Fetch".into(),
        "WebSearch" => "Web Search".into(),
        "Task" => "Agent".into(),
        other => match other
            .strip_prefix("mcp__")
            .and_then(|rest| rest.split_once("__"))
        {
            Some((_, tool)) => tool.to_string(),
            None => other.to_string(),
        },
    }
}

fn counts(added: usize, removed: usize) -> String {
    format!("+{added} −{removed}")
}
