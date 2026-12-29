//! One standard Flux edit per affected path. The first update completes the running item;
//! sibling cards keep its subagent parent. Each snapshot participates in turn totals once.

use std::collections::HashMap;
use std::path::Path;

use flux_agent::{AgentEvent, FileDiff, ToolResult, ToolState};
use serde_json::Value;

use crate::diff::{
    FileChangeEntry, FileChangeKind, project_changes, reconstruct_file_diffs, structured_patch,
};
use crate::model::translate::{CodexTranslator, describe_file_changes, summarize_file_changes};

pub(in crate::model::translate) fn in_project(
    root: Option<&Path>,
    change: &FileChangeEntry,
) -> bool {
    root.is_some_and(|root| {
        flux_agent::project_file(root, &change.path).is_some()
            && !matches!(&change.kind, FileChangeKind::Update { move_path: Some(dest) }
                if flux_agent::project_file(root, dest).is_none())
    })
}

pub(in crate::model::translate) fn complete_patch(
    translator: &mut CodexTranslator,
    item: &Value,
    id: &str,
    parent: Option<String>,
) -> Vec<AgentEvent> {
    let root = translator.cwd.as_deref();
    let tracked = translator.file_changes.remove(id);
    let mut changes = project_changes(&item["changes"], root);
    if (item["changes"].is_null() || item["changes"].as_array().is_some_and(Vec::is_empty))
        && let Some(t) = &tracked
        && t.changes.iter().all(|change| in_project(root, change))
    {
        changes = t.changes.clone();
    }
    let state = match item["status"].as_str() {
        Some("completed") => ToolState::Done,
        Some("declined") => ToolState::Denied,
        Some("interrupted" | "cancelled") => ToolState::Interrupted,
        _ => ToolState::Failed,
    };
    let started = translator.started_items.contains(id);
    if state != ToolState::Done || changes.is_empty() {
        return card(id, parent, started, &changes, state, None, root);
    }
    let diffs = if translator.replaying {
        translator.history_diffs.remove(id).unwrap_or_default()
    } else {
        let before = tracked.map(|t| t.pre_snapshots).unwrap_or_default();
        reconstruct_file_diffs(&changes, &before)
    };
    let mut diffs: HashMap<_, _> = diffs.into_iter().map(|d| (d.path.clone(), d)).collect();
    let mut events = Vec::new();
    let mut index = 0;
    let mut emit = |change: FileChangeEntry, diff| {
        let key = if index == 0 {
            id.to_string()
        } else {
            format!("{id}:file:{index}")
        };
        events.extend(card(
            &key,
            parent.clone(),
            started && index == 0,
            &[change],
            state,
            diff,
            root,
        ));
        index += 1;
    };
    for change in changes {
        let diff = diffs.remove(&change.path);
        if let FileChangeKind::Update {
            move_path: Some(dest),
        } = &change.kind
            && let Some(old) = diff.as_ref().and_then(|d| d.old_text.clone())
            && let Some(new) = diffs.remove(dest)
        {
            emit(
                FileChangeEntry {
                    path: change.path,
                    kind: FileChangeKind::Delete,
                    diff: old,
                },
                diff,
            );
            emit(snapshot_change(&new), Some(new));
        } else {
            emit(change, diff);
        }
    }
    events
}

pub(in crate::model::translate) fn command_cards(
    id: &str,
    parent: Option<String>,
    diffs: Vec<FileDiff>,
    root: &Path,
) -> Vec<AgentEvent> {
    let mut events = Vec::new();
    for (index, diff) in diffs.into_iter().enumerate() {
        if flux_agent::project_file(root, &diff.path).as_ref() != Some(&diff.path)
            || diff.old_text.as_ref() == Some(&diff.new_text)
            || std::fs::read_to_string(&diff.path).as_ref().ok() != Some(&diff.new_text)
        {
            continue;
        }
        let change = snapshot_change(&diff);
        events.extend(card(
            &format!("{id}:file:{index}"),
            parent.clone(),
            false,
            &[change],
            ToolState::Done,
            Some(diff),
            Some(root),
        ));
    }
    events
}

fn card(
    id: &str,
    parent: Option<String>,
    started: bool,
    changes: &[FileChangeEntry],
    state: ToolState,
    diff: Option<FileDiff>,
    root: Option<&Path>,
) -> Vec<AgentEvent> {
    let (name, call, input, _) = describe_file_changes(changes);
    let mut events = Vec::new();
    let (input, call) = if started {
        (Some(input), Some(call))
    } else {
        events.push(AgentEvent::ToolStart {
            tool_use_id: id.into(),
            parent,
            name,
            input,
            call,
            state: ToolState::Running,
            activity_label: None,
        });
        (None, None)
    };
    let structured = match changes {
        [change] if state == ToolState::Done => structured_patch(change),
        _ => None,
    };
    events.push(AgentEvent::ToolUpdate {
        tool_use_id: id.into(),
        state: Some(state),
        input,
        call,
        result: Some(ToolResult {
            text: summarize_file_changes(changes, state, root),
            is_error: state == ToolState::Failed,
            images: Vec::new(),
            diffs: diff.into_iter().collect(),
            structured,
        }),
        task: None,
    });
    events
}

/// A command supplies complete images, so trim equal leading and trailing lines for its card.
fn snapshot_change(diff: &FileDiff) -> FileChangeEntry {
    let Some(old) = &diff.old_text else {
        return FileChangeEntry {
            path: diff.path.clone(),
            kind: FileChangeKind::Add,
            diff: diff.new_text.clone(),
        };
    };
    let before: Vec<_> = old.lines().collect();
    let after: Vec<_> = diff.new_text.lines().collect();
    let prefix = before
        .iter()
        .zip(&after)
        .take_while(|(a, b)| a == b)
        .count();
    let suffix = before[prefix..]
        .iter()
        .rev()
        .zip(after[prefix..].iter().rev())
        .take_while(|(a, b)| a == b)
        .count();
    let removed = &before[prefix..before.len() - suffix];
    let added = &after[prefix..after.len() - suffix];
    let start = |len| prefix + usize::from(len != 0);
    let mut hunk = format!(
        "@@ -{},{} +{},{} @@\n",
        start(removed.len()),
        removed.len(),
        start(added.len()),
        added.len()
    );
    for (tag, lines) in [('-', removed), ('+', added)] {
        for line in lines {
            hunk.push(tag);
            hunk.push_str(line);
            hunk.push('\n');
        }
    }
    FileChangeEntry {
        path: diff.path.clone(),
        kind: FileChangeKind::Update { move_path: None },
        diff: hunk,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use flux_agent::{EntryKind, Session, ToolCall};
    use serde_json::json;

    #[test]
    fn child_patch_updated_and_repeated_completion_make_two_cards_once() {
        let dir = tempfile::tempdir().unwrap();
        let mut tr = CodexTranslator::new();
        tr.set_cwd(dir.path());
        tr.set_main_thread_id("main");
        let mut session = Session::new("chatgpt".into(), dir.path().into());
        let patch =
            json!({"threadId":"child","item":{"type":"fileChange","id":"p","status":"completed"}});
        for (method, params) in [
            (
                "item/started",
                json!({"threadId":"main","item":{"type":"subAgentActivity","kind":"started","id":"s","agentThreadId":"child"}}),
            ),
            ("item/started", patch.clone()),
            (
                "item/fileChange/patchUpdated",
                json!({"threadId":"child","itemId":"p","changes":[
                    {"path":"a","kind":{"type":"add"},"diff":"added\n"},
                    {"path":"b","kind":{"type":"delete"},"diff":"deleted\n"}
                ]}),
            ),
            ("item/completed", patch.clone()),
            ("item/completed", patch),
        ] {
            for event in tr.translate_notification(method, &params) {
                session.apply_event(event);
            }
        }
        let children = &session.tool("subagent-child").unwrap().children;
        assert_eq!(children.len(), 2);
        for child in children {
            let EntryKind::Tool(tool) = &child.kind else {
                panic!()
            };
            assert!(matches!(
                tool.call,
                ToolCall::Write { .. } | ToolCall::Edit { .. }
            ));
            let restore = session.edit_restore(child.id).unwrap();
            assert_eq!(Some(&restore.path), tool.call.edited_path());
            assert!(tool.result.as_ref().unwrap().structured.is_some());
        }
    }

    #[test]
    fn command_needs_verified_bytes_and_ignores_shell_output() {
        let dir = tempfile::tempdir().unwrap();
        let mut tr = CodexTranslator::new();
        tr.set_cwd(dir.path());
        for (id, command, content, expected) in [
            ("a", "cat f", "foreign\n", 0),
            ("b", "echo x > f", "different\n", 0),
            ("c", "echo x > f", "x\n", 1),
            ("d", "echo x > f", "x\n", 0),
        ] {
            let mut params = json!({"item":{"type":"commandExecution","id":id,"command":command}});
            tr.translate_notification("item/started", &params);
            std::fs::write(dir.path().join("f"), content).unwrap();
            params["item"]["status"] = json!("completed");
            params["item"]["exitCode"] = json!(0);
            params["item"]["aggregatedOutput"] = json!("Success. Updated the following files: f");
            let events = tr.translate_notification("item/completed", &params);
            assert_eq!(
                events
                    .iter()
                    .filter(|e| matches!(e, AgentEvent::ToolStart { .. }))
                    .count(),
                expected
            );
        }
    }
}
