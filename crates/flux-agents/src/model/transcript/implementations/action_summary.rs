use std::collections::HashSet;
use std::path::Path;

use flux_agent::{Entry, EntryKind, Session, ToolCall, ToolEntry, ToolState};

use super::step_rows::is_action;
use super::tool_labels::edited_paths;
use crate::model::transcript::{
    ActionSummary, BackgroundRun, CallPath, agent_running, background_run, exit_code, was_declined,
};

impl ActionSummary {
    /// Count calls, not the shorter rows made from consecutive reads or plugin calls. Only
    /// inspect paths, never the contents of a diff or the output of a collapsed command.
    pub(crate) fn for_run<'a>(model: &Session, entries: &'a [Entry]) -> Self {
        let mut summary = Self::default();
        let mut files = HashSet::new();
        let relative = |path: &'a Path| path.strip_prefix(&model.info.cwd).unwrap_or(path);
        for entry in entries {
            let EntryKind::Tool(tool) = &entry.kind else {
                continue;
            };
            if !is_action(&entry.kind) {
                continue;
            }
            summary.actions += 1;
            let (state, _) = action_status(model, tool);
            summary.running |= matches!(state, ToolState::Running | ToolState::Streaming);
            summary.errors += usize::from(state == ToolState::Failed);
            // The same file can appear in the call, in a multi-file patch and in later diffs.
            if let Some(path) = tool.call_path() {
                files.insert(relative(path));
            }
            if let Some(paths) = edited_paths(tool) {
                files.extend(
                    paths
                        .into_iter()
                        .filter(|p| !p.is_empty())
                        .map(|p| relative(Path::new(p))),
                );
            }
            if let Some(result) = &tool.result {
                for diff in &result.diffs {
                    if !diff.path.as_os_str().is_empty() {
                        files.insert(relative(&diff.path));
                    }
                }
            }
        }
        summary.files = files.len();
        summary
    }
}

/// Keep the outer error count and progress indicator in sync with the command's own line.
/// A background task can outlive the tool call that started it.
pub(crate) fn action_status(model: &Session, tool: &ToolEntry) -> (ToolState, Option<i32>) {
    let mut state = tool.state;
    let mut exit = None;
    match tool.call {
        ToolCall::Command { background, .. } => {
            exit = exit_code(tool);
            if background && state == ToolState::Done {
                match background_run(model, tool) {
                    Some(BackgroundRun::Running) => state = ToolState::Running,
                    Some(BackgroundRun::Failed) => state = ToolState::Failed,
                    Some(BackgroundRun::Stopped) => state = ToolState::Interrupted,
                    Some(BackgroundRun::Exited(code)) => exit = Some(code),
                    None => {}
                }
            }
        }
        ToolCall::Subagent { .. } if agent_running(tool) => state = ToolState::Running,
        ToolCall::Subagent { .. }
            if tool.task.as_ref().and_then(|task| task.status.as_deref()) == Some("failed") =>
        {
            state = ToolState::Failed
        }
        _ => {}
    }
    if exit.is_some_and(|code| code != 0)
        || tool.result.as_ref().is_some_and(|result| result.is_error)
    {
        state = ToolState::Failed;
    }
    if was_declined(tool) {
        state = ToolState::Denied;
    }
    (state, exit)
}
