use std::path::Path;

use flux_agent::{Entry, EntryId, EntryKind, ShellEntry, TaskItem, ToolCall, ToolEntry};

use crate::agents::transcript;
use crate::agents::ui::search::ChatSearch;
use crate::base::markdown;

/// The current match as its entry and its number among the entry's matches.
pub(in crate::agents::ui::search) fn current_entry(
    search: &ChatSearch,
) -> Option<(EntryId, usize)> {
    let mut current = search.current?;
    for (id, count) in &search.found {
        if current < *count {
            return Some((*id, current));
        }
        current -= count;
    }
    None
}

/// The entries of the conversation that have matches of `needle`, with their counts.
pub(crate) fn find(
    entries: &[Entry],
    root: &Path,
    tasks: &[TaskItem],
    needle: &[char],
) -> Vec<(EntryId, usize)> {
    if needle.is_empty() {
        return Vec::new();
    }
    entries
        .iter()
        .filter_map(|entry| {
            let count: usize = entry_texts(entry, root, tasks)
                .iter()
                .map(|text| markdown::occurrences(text, needle).len())
                .sum();
            (count > 0).then_some((entry.id, count))
        })
        .collect()
}

/// The texts of an entry the transcript marks, in the order it draws them. Keep in step with the
/// transcript's marks (`Renderer::marks`).
pub(crate) fn entry_texts(entry: &Entry, root: &Path, tasks: &[TaskItem]) -> Vec<String> {
    match &entry.kind {
        EntryKind::User(user) => {
            let text = transcript::bubble_text(&user.text);
            if text.trim().is_empty() {
                Vec::new()
            } else {
                vec![text.to_string()]
            }
        }
        EntryKind::Text { text, .. } => markdown::block_texts(&markdown::parse(text)),
        EntryKind::Tool(tool) => tool_texts(tool, root, tasks),
        EntryKind::Shell(shell) => shell_texts(shell),
        _ => Vec::new(),
    }
}

fn tool_texts(tool: &ToolEntry, root: &Path, tasks: &[TaskItem]) -> Vec<String> {
    match &tool.call {
        // The card makes its body before its header.
        ToolCall::Command { command, .. } => {
            let mut texts = transcript::bash_body_texts(tool, command);
            texts.push(transcript::first_line(command));
            texts
        }
        ToolCall::Subagent { .. } => transcript::agent_card_answer(tool).into_iter().collect(),
        ToolCall::Edit { .. } | ToolCall::Write { .. } | ToolCall::NotebookEdit { .. } => {
            Vec::new()
        }
        _ => {
            let detail = transcript::tool_summary(tool, root, tasks).detail;
            if detail.is_empty() {
                Vec::new()
            } else {
                vec![detail]
            }
        }
    }
}

fn shell_texts(shell: &ShellEntry) -> Vec<String> {
    let mut texts = vec![transcript::first_line(&shell.command)];
    let output = shell.output.trim_end();
    if !output.is_empty() {
        texts.push(output.to_string());
    }
    texts
}

#[cfg(test)]
mod tests {
    use super::{entry_texts, find};
    use flux_agent::session::UserEntry;
    use flux_agent::{Entry, EntryKind, ShellEntry, ShellState};
    use std::path::Path;

    fn entry(id: u64, kind: EntryKind) -> Entry {
        Entry { id, kind }
    }

    fn user(text: &str) -> EntryKind {
        EntryKind::User(UserEntry {
            uuid: None,
            text: text.to_string(),
            images: Vec::new(),
            queued: false,
            cancelled: false,
            at: None,
        })
    }

    fn needle(query: &str) -> Vec<char> {
        query.to_lowercase().chars().collect()
    }

    #[test]
    fn matches_are_counted_by_entry_case_insensitively() {
        let entries = vec![
            entry(1, user("Why does the Config fail?")),
            entry(
                2,
                EntryKind::Text {
                    text:
                        "The **config** reads `CONFIG_PATH` first.\n\n```rust\nlet config = 1;\n```"
                            .to_string(),
                    streaming: false,
                },
            ),
            entry(3, user("thanks")),
        ];
        let found = find(&entries, Path::new("/p"), &[], &needle("config"));
        assert_eq!(found, vec![(1, 1), (2, 3)]);
        assert!(find(&entries, Path::new("/p"), &[], &needle("")).is_empty());
    }

    #[test]
    fn a_message_is_searched_without_its_edge_mentions() {
        let entries = vec![entry(1, user("@src/config.rs#L1-2 explain the config"))];
        assert_eq!(
            entry_texts(&entries[0], Path::new("/p"), &[]),
            vec!["explain the config".to_string()]
        );
        assert_eq!(
            find(&entries, Path::new("/p"), &[], &needle("config")),
            vec![(1, 1)]
        );
    }

    #[test]
    fn a_command_and_its_output_are_searched() {
        let shell = EntryKind::Shell(ShellEntry {
            command: "cargo test".to_string(),
            output: "test a ... ok\ntest b ... FAILED\n".to_string(),
            state: ShellState::Done,
            exit_code: Some(101),
            duration: None,
            started: None,
            delivered: true,
        });
        let entries = vec![entry(7, shell)];
        assert_eq!(
            find(&entries, Path::new("/p"), &[], &needle("test")),
            vec![(7, 3)]
        );
    }
}
