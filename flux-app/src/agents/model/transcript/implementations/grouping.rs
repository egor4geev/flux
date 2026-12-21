use crate::agents::model::transcript::Open;
use std::collections::HashMap;
use std::sync::Arc;

use flux_agent::session::UserEntry;
use flux_agent::{Entry, EntryId, EntryKind, Session, ToolCall, ToolEntry, ToolState};

use crate::agents::api::SessionToolHost;
use crate::agents::model::transcript::{Item, is_hidden, is_minor};

/// A foreground command can share a chain with its neighbors. Keep background tasks,
/// approvals, errors and file changes on their own cards.
fn chain_command(entry: &Entry) -> bool {
    let EntryKind::Tool(tool) = &entry.kind else {
        return false;
    };
    matches!(
        tool.call,
        ToolCall::Command {
            background: false,
            ..
        }
    ) && matches!(
        tool.state,
        ToolState::Done | ToolState::Running | ToolState::Streaming
    ) && tool.result.as_ref().is_none_or(|result| {
        !result.is_error
            && result.diffs.is_empty()
            && result.images.is_empty()
            && result.structured.as_ref().is_none_or(|value| {
                value["exitCode"].as_i64().is_none_or(|code| code == 0)
                    && value["interrupted"] != true
            })
    }) && crate::agents::model::transcript::exit_code(tool).is_none_or(|code| code == 0)
}

/// Keep the remote step stream limited to the same minor actions as before.
pub(crate) fn items(entries: &[Entry], owner: &dyn Fn(&Entry) -> Option<Arc<str>>) -> Vec<Item> {
    grouped_items(entries, owner, false)
}

/// Local chat also folds consecutive shell calls, including multi-statement scripts.
pub(in crate::agents) fn chat_items(
    entries: &[Entry],
    owner: &dyn Fn(&Entry) -> Option<Arc<str>>,
) -> Vec<Item> {
    grouped_items(entries, owner, true)
}

/// The list's items over `entries`: one per shown entry, Claude's minor steps in a row as one
/// group. Hidden entries (thinking without text, an empty text) belong to no item and don't break
/// a group. A lone minor step is its own item: a group of one thought would be «Thought» opening
/// to another «Thought» (the author, after 10.2).
///
/// A plugin's tools' steps (API 0.5) group apart: `owner` names the plugin of a step. Claude's
/// thoughts between a plugin's steps stay in its group — Claude thinks between the calls, and
/// «FluxGram · 5 steps» would otherwise never form (FluxGram part 6); one after its last step
/// (more may come) stays while nothing else follows it.
fn grouped_items(
    entries: &[Entry],
    owner: &dyn Fn(&Entry) -> Option<Arc<str>>,
    local: bool,
) -> Vec<Item> {
    fn close(open: Open, items: &mut Vec<Item>) {
        items.push(match open.shown {
            1 => Item::Entry(open.start),
            _ => Item::Group {
                start: open.start,
                end: open.end,
            },
        });
    }
    let mut items = Vec::new();
    let mut group: Option<Open> = None;
    let mut visible = entries
        .iter()
        .enumerate()
        .filter(|(_, entry)| !is_hidden(&entry.kind))
        .peekable();
    while let Some((index, entry)) = visible.next() {
        // A command shares a chain with adjacent calls. A lone inspection can still
        // join other minor steps. Keep failures and requests for approval visible.
        let minor = if local
            && matches!(&entry.kind, EntryKind::Tool(tool) if matches!(tool.call, ToolCall::Command { .. }))
        {
            chain_command(entry)
                && (group
                    .as_ref()
                    .is_some_and(|open| chain_command(&entries[open.end - 1]))
                    || visible.peek().is_some_and(|(_, next)| chain_command(next))
                    || is_minor(&entry.kind))
        } else {
            is_minor(&entry.kind)
        };
        if minor {
            // A thought within a plugin's steps: the next shown step decides.
            let thought = matches!(entry.kind, EntryKind::Thinking { .. });
            if let Some(open) = group
                .as_mut()
                .filter(|open| thought && open.owner.is_some())
            {
                let next = entries[index + 1..].iter().find(|entry| {
                    !is_hidden(&entry.kind) && !matches!(entry.kind, EntryKind::Thinking { .. })
                });
                if next.is_none_or(|next| is_minor(&next.kind) && owner(next) == open.owner) {
                    open.end = index + 1;
                    open.shown += 1;
                    continue;
                }
            }
            let owner = owner(entry);
            group = Some(match group {
                Some(open) if open.owner == owner => Open {
                    end: index + 1,
                    shown: open.shown + 1,
                    ..open
                },
                other => {
                    if let Some(open) = other {
                        close(open, &mut items);
                    }
                    Open {
                        start: index,
                        end: index + 1,
                        shown: 1,
                        owner,
                    }
                }
            });
            continue;
        }
        if let Some(open) = group.take() {
            close(open, &mut items);
        }
        items.push(Item::Entry(index));
    }
    if let Some(open) = group {
        close(open, &mut items);
    }
    items
}

/// The plugin whose tool a step called (API 0.5), if it is one.
pub(in crate::agents) fn plugin_of(entry: &Entry, tools: &dyn SessionToolHost) -> Option<Arc<str>> {
    match &entry.kind {
        EntryKind::Tool(tool) => tools.of_step(&tool.name).map(|tool| tool.plugin.clone()),
        _ => None,
    }
}

/// Which item shows each entry; a subagent's entries (at any depth) go by their Agent call's.
pub(in crate::agents) fn item_index(entries: &[Entry], items: &[Item]) -> HashMap<EntryId, usize> {
    fn nested(children: &[Entry], item: usize, index: &mut HashMap<EntryId, usize>) {
        for child in children {
            index.insert(child.id, item);
            if let EntryKind::Tool(tool) = &child.kind {
                nested(&tool.children, item, index);
            }
        }
    }
    let mut index = HashMap::new();
    for (item, range) in items.iter().map(|item| item.range()).enumerate() {
        for entry in entries.get(range).into_iter().flatten() {
            index.insert(entry.id, item);
            if let EntryKind::Tool(tool) = &entry.kind {
                nested(&tool.children, item, &mut index);
            }
        }
    }
    index
}

/// The entries a transcript shows: the session's conversation, or the subagent's of the Agent call
/// `scope` (nothing, if the call is gone).
pub(crate) fn scope_entries(model: &Session, scope: Option<EntryId>) -> &[Entry] {
    match scope {
        None => &model.entries,
        Some(id) => find_tool(&model.entries, id).map_or(&[], |tool| tool.children.as_slice()),
    }
}

/// The tool call with the entry id `id`, at any depth (subagents' calls too).
pub(crate) fn find_tool(entries: &[Entry], id: EntryId) -> Option<&ToolEntry> {
    entries.iter().find_map(|entry| match &entry.kind {
        EntryKind::Tool(tool) if entry.id == id => Some(tool.as_ref()),
        EntryKind::Tool(tool) => find_tool(&tool.children, id),
        _ => None,
    })
}

/// The user's message with the entry id `id`, at any depth (a subagent's view shows its own).
pub(crate) fn find_user(entries: &[Entry], id: EntryId) -> Option<&UserEntry> {
    entries.iter().find_map(|entry| match &entry.kind {
        EntryKind::User(user) if entry.id == id => Some(user),
        EntryKind::Tool(tool) => find_user(&tool.children, id),
        _ => None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agents::model::transcript::{
        BackgroundRun, LineKind, background_run, command_output, first_changed_line, group_summary,
        patch_counts, patch_lines, tool_image_filename, tool_summary,
    };
    use crate::base::icons::IconName;
    use serde_json::Value;
    use std::path::{Path, PathBuf};
    use std::time::Instant;

    use flux_agent::AgentId;

    use flux_agent::session::ToolResult;

    use serde_json::json;

    fn tool(name: &str, call: ToolCall, input: Value, result: Option<Value>) -> ToolEntry {
        ToolEntry {
            started: Instant::now(),
            tool_use_id: "t1".into(),
            name: name.into(),
            call,
            input,
            state: ToolState::Done,
            result: result.map(|structured| ToolResult {
                text: String::new(),
                is_error: false,
                images: Vec::new(),
                diffs: Vec::new(),
                structured: Some(structured),
            }),
            children: Vec::new(),
            task: None,
        }
    }

    #[test]
    fn a_background_command_shows_its_task() {
        let model = Session::new(AgentId::from("claude"), PathBuf::from("/project"));
        let mut bash = tool(
            "Bash",
            ToolCall::Command {
                command: "sleep 3".into(),
                description: None,
                background: true,
            },
            json!({"command": "sleep 3", "run_in_background": true}),
            None,
        );
        // An old session's call: nothing known about its task.
        assert_eq!(background_run(&model, &bash), None);
        let ended = |status: &str, summary: Option<&str>| flux_agent::session::TaskProgress {
            status: Some(status.into()),
            summary: summary.map(String::from),
            background: true,
            ..Default::default()
        };
        // Running, but the session doesn't list it (the process is gone): not shown as running.
        bash.task = Some(ended("running", None));
        assert_eq!(background_run(&model, &bash), None);
        bash.task = Some(ended(
            "completed",
            Some("Background command \"Sleep\" completed (exit code 2)"),
        ));
        assert_eq!(
            background_run(&model, &bash),
            Some(BackgroundRun::Exited(2))
        );
        bash.task = Some(ended("completed", None));
        assert_eq!(
            background_run(&model, &bash),
            Some(BackgroundRun::Exited(0))
        );
        bash.task = Some(ended("killed", None));
        assert_eq!(background_run(&model, &bash), Some(BackgroundRun::Stopped));
        bash.task = Some(ended("failed", None));
        assert_eq!(background_run(&model, &bash), Some(BackgroundRun::Failed));
    }

    #[test]
    fn patches_are_numbered_with_gaps_between_hunks() {
        let structured = json!({ "structuredPatch": [
            { "oldStart": 3, "newStart": 3, "lines": [" a", "-b", "+B", "+C", " d"] },
            { "oldStart": 20, "newStart": 21, "lines": ["-x", "\\ No newline at end of file"] },
        ]});
        let lines = patch_lines(&structured);
        let kinds: Vec<LineKind> = lines.iter().map(|line| line.kind).collect();
        assert_eq!(
            kinds,
            [
                LineKind::Context,
                LineKind::Removed,
                LineKind::Added,
                LineKind::Added,
                LineKind::Context,
                LineKind::Gap,
                LineKind::Removed
            ]
        );
        assert_eq!((lines[1].old, lines[1].new), (Some(4), None));
        assert_eq!((lines[3].old, lines[3].new), (None, Some(5)));
        assert_eq!((lines[4].old, lines[4].new), (Some(5), Some(6)));
        assert_eq!(lines[6].old, Some(20));
        assert_eq!(patch_counts(&structured), Some((2, 2)));
        assert_eq!(first_changed_line(&structured), Some(3));
    }

    #[test]
    fn rows_summarize_their_calls() {
        let root = Path::new("/p");
        let read = tool(
            "Read",
            ToolCall::Read {
                path: PathBuf::from("/p/src/main.rs"),
                offset: None,
                limit: None,
            },
            json!({ "file_path": "/p/src/main.rs" }),
            Some(
                json!({ "type": "text", "file": { "startLine": 10, "numLines": 31, "totalLines": 200 } }),
            ),
        );
        let summary = tool_summary(&read, root, &[]);
        assert_eq!(summary.detail, "src/main.rs");
        assert_eq!(summary.meta.as_deref(), Some("lines 10–40"));
        assert_eq!(summary.line, Some(9));
        let edit = tool(
            "Edit",
            ToolCall::Edit {
                path: PathBuf::from("/p/a.rs"),
                old: "x".into(),
                new: "y".into(),
                replace_all: false,
            },
            json!({ "file_path": "/p/a.rs", "old_string": "x", "new_string": "y" }),
            Some(
                json!({ "structuredPatch": [{ "oldStart": 1, "newStart": 1, "lines": ["-x", "+y"] }] }),
            ),
        );
        assert_eq!(
            tool_summary(&edit, root, &[]).meta.as_deref(),
            Some("+1 −1")
        );
        let bash = tool(
            "Bash",
            ToolCall::Command {
                command: "cargo test\ncargo clippy".into(),
                description: None,
                background: false,
            },
            json!({ "command": "cargo test\ncargo clippy" }),
            None,
        );
        let summary = tool_summary(&bash, root, &[]);
        assert_eq!(summary.detail, "cargo test …");
        assert!(summary.code);
        let outside = tool(
            "Read",
            ToolCall::Read {
                path: PathBuf::from("/etc/hosts"),
                offset: None,
                limit: None,
            },
            json!({ "file_path": "/etc/hosts" }),
            None,
        );
        assert_eq!(tool_summary(&outside, root, &[]).detail, "/etc/hosts");
        // ChatGPT's patch of several files: their names, not the step's JSON.
        let patch = tool(
            "Edit",
            ToolCall::Other {
                title: "Edit 2 files".into(),
            },
            json!({ "paths": [root.join("src/main.rs"), root.join("notes/tasks.txt")] }),
            None,
        );
        let summary = tool_summary(&patch, root, &[]);
        assert_eq!(summary.icon, IconName::Pencil);
        assert_eq!(summary.title.as_ref(), "Edit");
        assert_eq!(summary.detail, "src/main.rs, notes/tasks.txt");
        assert_eq!(summary.meta.as_deref(), Some("2 files"));
        assert!(!summary.code);
    }

    #[test]
    fn minor_steps_fold_into_groups() {
        let read = |id: EntryId| Entry {
            id,
            kind: EntryKind::Tool(Box::new(tool(
                "Read",
                ToolCall::Read {
                    path: PathBuf::from("/p/a.rs"),
                    offset: None,
                    limit: None,
                },
                json!({ "file_path": "/p/a.rs" }),
                None,
            ))),
        };
        let text = |id: EntryId, text: &str| Entry {
            id,
            kind: EntryKind::Text {
                text: text.into(),
                streaming: false,
            },
        };
        let bash = Entry {
            id: 9,
            kind: EntryKind::Tool(Box::new(tool(
                "Bash",
                ToolCall::Command {
                    command: "ls".into(),
                    description: None,
                    background: false,
                },
                json!({ "command": "ls" }),
                None,
            ))),
        };
        let entries = vec![
            read(1),
            text(2, ""),
            read(3),
            text(4, "Done."),
            bash,
            read(6),
        ];
        // The command and read after the answer share a group.
        assert_eq!(
            items(&entries, &|_| None),
            [
                Item::Group { start: 0, end: 3 },
                Item::Entry(3),
                Item::Group { start: 4, end: 6 },
            ]
        );
        let shown: Vec<&Entry> = entries[..3].iter().collect();
        assert_eq!(group_summary(&shown), "Read 1 file");
        let shown: Vec<&Entry> = entries[4..].iter().collect();
        assert_eq!(group_summary(&shown), "Read 1 file · 1 command");
    }

    fn command(id: EntryId, command: &str, background: bool) -> Entry {
        Entry {
            id,
            kind: EntryKind::Tool(Box::new(tool(
                "Bash",
                ToolCall::Command {
                    command: command.into(),
                    description: None,
                    background,
                },
                json!({ "command": command }),
                None,
            ))),
        }
    }

    #[test]
    fn consecutive_shell_calls_share_one_chain_and_keep_their_ids() {
        let mut entries: Vec<_> = (1..=7)
            .map(|id| command(id, "cd project; pwd\ncat counter.txt", false))
            .collect();
        assert_eq!(chat_items(&entries[..1], &|_| None), [Item::Entry(0)]);
        assert_eq!(items(&entries, &|_| None).len(), 7);
        entries.insert(
            2,
            Entry {
                id: 8,
                kind: EntryKind::Text {
                    text: String::new(),
                    streaming: false,
                },
            },
        );
        let shown = chat_items(&entries, &|_| None);
        assert_eq!(shown, [Item::Group { start: 0, end: 8 }]);
        let index = item_index(&entries, &shown);
        for id in 1..=7 {
            assert_eq!(index[&id], 0);
        }
    }

    #[test]
    fn shell_chains_stop_at_messages_background_tasks_and_failed_calls() {
        let mut failed = command(6, "ls", false);
        if let EntryKind::Tool(tool) = &mut failed.kind {
            tool.state = ToolState::Failed;
        }
        let entries = [
            command(1, "pwd", false),
            command(2, "cd project && cargo check", false),
            Entry {
                id: 3,
                kind: EntryKind::Text {
                    text: "Result".into(),
                    streaming: false,
                },
            },
            command(4, "cargo fmt", false),
            command(5, "tail -f log", true),
            failed,
            command(7, "cargo check", false),
            command(8, "git status", false),
        ];
        assert_eq!(
            chat_items(&entries, &|_| None),
            [
                Item::Group { start: 0, end: 2 },
                Item::Entry(2),
                Item::Entry(3),
                Item::Entry(4),
                Item::Entry(5),
                Item::Group { start: 6, end: 8 },
            ]
        );
    }

    #[test]
    fn command_metadata_with_only_an_exit_code_keeps_aggregated_output() {
        let mut command = tool(
            "Bash",
            ToolCall::Command {
                command: "ls\npwd".into(),
                description: None,
                background: false,
            },
            json!({}),
            Some(json!({ "exitCode": 0 })),
        );
        command.result.as_mut().unwrap().text = "counter.txt\n/project".into();
        assert_eq!(
            command_output(&command),
            ("counter.txt\n/project", "", false)
        );
    }

    #[test]
    fn image_generation_shows_the_original_prompt_as_a_standalone_step() {
        let step = tool(
            "imageGeneration",
            ToolCall::ImageGeneration {
                prompt: "Луна 🌙".into(),
                revised_prompt: Some("Moon".into()),
                saved_path: Some(PathBuf::from("moon.png")),
            },
            json!({}),
            None,
        );
        let summary = tool_summary(&step, Path::new("."), &[]);
        assert_eq!(summary.detail, "Луна 🌙");
        assert!(!is_minor(&EntryKind::Tool(Box::new(step))));
    }

    #[test]
    fn tool_image_filename_prefers_saved_path_then_fallbacks() {
        let generated = tool(
            "imageGeneration",
            ToolCall::ImageGeneration {
                prompt: "cat".into(),
                revised_prompt: None,
                saved_path: Some(PathBuf::from("/tmp/cat-01.png")),
            },
            json!({}),
            None,
        );
        assert_eq!(
            tool_image_filename(&generated, 0, "image/png"),
            "cat-01.png"
        );
        assert_eq!(
            tool_image_filename(&generated, 1, "image/jpeg"),
            "generated-image-2.jpg"
        );
        let mcp = tool(
            "mcp__fluxgram__view_media",
            ToolCall::Mcp {
                server: "fluxgram".into(),
                tool: "view_media".into(),
            },
            json!({}),
            None,
        );
        assert_eq!(tool_image_filename(&mcp, 0, "image/webp"), "image-1.webp");
    }

    #[test]
    fn thoughts_between_a_plugin_s_steps_stay_in_its_group() {
        let step = |id: EntryId, name: &str| {
            let call = if let Some(rest) = name.strip_prefix("mcp__") {
                let (server, tool_name) = rest.split_once("__").unwrap_or((rest, ""));
                ToolCall::Mcp {
                    server: server.into(),
                    tool: tool_name.into(),
                }
            } else if name == "Read" {
                ToolCall::Read {
                    path: PathBuf::new(),
                    offset: None,
                    limit: None,
                }
            } else {
                ToolCall::Other { title: name.into() }
            };
            Entry {
                id,
                kind: EntryKind::Tool(Box::new(tool(name, call, json!({}), None))),
            }
        };
        let thought = |id: EntryId| Entry {
            id,
            kind: EntryKind::Thinking {
                text: "Let me read more.".into(),
                tokens: 12,
                streaming: false,
                duration: None,
                started: std::time::Instant::now(),
            },
        };
        let text = Entry {
            id: 9,
            kind: EntryKind::Text {
                text: "Here it is.".into(),
                streaming: false,
            },
        };
        let plugin = |entry: &Entry| match &entry.kind {
            EntryKind::Tool(tool) if tool.name.starts_with("mcp__flux__fluxgram_") => {
                Some(Arc::from("flux.fluxgram"))
            }
            _ => None,
        };
        // A thought first, three steps with thoughts between them, a thought before the answer.
        let entries = vec![
            thought(1),
            step(2, "mcp__flux__fluxgram_chats"),
            thought(3),
            step(4, "mcp__flux__fluxgram_read_chat"),
            thought(5),
            step(6, "mcp__flux__fluxgram_read_chat"),
            thought(7),
            text.clone(),
        ];
        assert_eq!(
            items(&entries, &plugin),
            [
                Item::Entry(0),
                Item::Group { start: 1, end: 6 },
                Item::Entry(6),
                Item::Entry(7),
            ]
        );
        // While Claude works, a thought after the last step stays in the group: the next call
        // may well come.
        assert_eq!(
            items(&entries[..7], &plugin),
            [Item::Entry(0), Item::Group { start: 1, end: 7 }]
        );
        // Another tool between them breaks the group, as before; Claude's own groups don't take
        // a plugin's thoughts.
        let entries = vec![
            step(1, "mcp__flux__fluxgram_chats"),
            thought(2),
            step(3, "Read"),
            step(4, "mcp__flux__fluxgram_read_chat"),
        ];
        assert_eq!(
            items(&entries, &plugin),
            [
                Item::Entry(0),
                Item::Group { start: 1, end: 3 },
                Item::Entry(3)
            ]
        );
    }

    #[test]
    fn streaming_text_keeps_its_item_and_index() {
        let entry = |text: &str| Entry {
            id: 7,
            kind: EntryKind::Text {
                text: text.into(),
                streaming: true,
            },
        };
        for text in ["", "Hello", "Hello again"] {
            let entries = [entry(text)];
            let rows = items(&entries, &|_| None);
            assert_eq!(rows, [Item::Entry(0)]);
            assert_eq!(item_index(&entries, &rows).get(&7), Some(&0));
        }
    }
}
