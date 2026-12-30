use std::path::Path;

use flux_agent::{Entry, EntryId, EntryKind, ShellEntry, TaskItem, ToolCall, ToolEntry};

use crate::model::transcript::is_hidden;
use crate::transcript;
use crate::ui::search::{ChatSearch, SearchTexts};
use flux_base::markdown::{self, Needle};

/// The current match as its entry and its number among the entry's matches.
pub(in crate::ui::search) fn current_entry(search: &ChatSearch) -> Option<(EntryId, usize)> {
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
    needle: &Needle,
    texts: &mut SearchTexts,
) -> Vec<(EntryId, usize)> {
    if needle.is_empty() {
        return Vec::new();
    }
    entries
        .iter()
        .filter_map(|entry| {
            let count: usize = texts
                .of(entry, root, tasks)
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
    // Not drawn: a message still in the queue.
    if is_hidden(&entry.kind) {
        return Vec::new();
    }
    match &entry.kind {
        EntryKind::User(user) => {
            let (tone, body) = crate::model::transcript::classify_user_message(user);
            match tone {
                crate::model::transcript::MessageTone::User => {
                    let text = transcript::bubble_text(&body);
                    if text.trim().is_empty() {
                        Vec::new()
                    } else {
                        vec![crate::model::transcript::bubble_shown(text)]
                    }
                }
                crate::model::transcript::MessageTone::SubagentReply
                | crate::model::transcript::MessageTone::ParentTask => {
                    if body.trim().is_empty() {
                        Vec::new()
                    } else {
                        markdown::block_texts(&markdown::parse_with_breaks(&body))
                    }
                }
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
        ToolCall::Command { command, .. } => {
            let mut texts = vec![transcript::first_line(command)];
            texts.extend(transcript::bash_body_texts(tool, command));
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
    use super::entry_texts;
    use crate::ui::search::SearchTexts;
    use flux_agent::session::UserEntry;
    use flux_agent::{Entry, EntryKind, ShellEntry, ShellState};
    use flux_base::markdown::Needle;
    use std::path::Path;

    fn entry(id: u64, kind: EntryKind) -> Entry {
        Entry { id, kind }
    }

    fn user(text: &str) -> EntryKind {
        EntryKind::User(UserEntry {
            sender: None,
            uuid: None,
            text: text.to_string(),
            images: Vec::new(),
            queued: false,
            cancelled: false,
            at: None,
        })
    }

    fn needle(query: &str) -> Needle {
        Needle::new(query, false)
    }

    fn find(entries: &[Entry], needle: &Needle) -> Vec<(u64, usize)> {
        let mut texts = SearchTexts::default();
        super::find(entries, Path::new("/p"), &[], needle, &mut texts)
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
        let found = find(&entries, &needle("config"));
        assert_eq!(found, vec![(1, 1), (2, 3)]);
        assert!(find(&entries, &needle("")).is_empty());
    }

    #[test]
    fn a_message_is_searched_without_its_edge_mentions() {
        let entries = vec![entry(1, user("@src/config.rs#L1-2 explain the config"))];
        assert_eq!(
            entry_texts(&entries[0], Path::new("/p"), &[]),
            vec!["explain the config".to_string()]
        );
        assert_eq!(find(&entries, &needle("config")), vec![(1, 1)]);
    }

    #[test]
    fn code_in_a_message_is_searched_without_its_fence() {
        let entries = vec![entry(1, user("so:\n```rust\nlet rust = 1;\n```"))];
        assert_eq!(find(&entries, &needle("rust")), vec![(1, 1)]);
        assert!(find(&entries, &needle("```")).is_empty());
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
        assert_eq!(find(&entries, &needle("test")), vec![(7, 3)]);
    }

    #[test]
    fn mailbox_messages_are_searched_as_clean_markdown_including_hidden_lines() {
        let mut lines: Vec<String> = (1..=12).map(|i| format!("Line {i} details")).collect();
        lines.push("## **Hidden** target `needle_token`".to_string());
        let body = lines.join("\n");
        let reply = EntryKind::User(UserEntry {
            sender: None,
            uuid: None,
            text: format!("[Reply from subagent \"Audit\" (session secret-uuid-99)]\n\n{body}"),
            images: Vec::new(),
            queued: false,
            cancelled: false,
            at: None,
        });
        let parent = EntryKind::User(UserEntry {
            sender: Some(flux_agent::session::AgentSender::Parent("Lead".into())),
            uuid: None,
            text: "Check **needle_token** below\n\n- item".to_string(),
            images: Vec::new(),
            queued: false,
            cancelled: false,
            at: None,
        });
        let entries = vec![entry(10, reply), entry(11, parent)];
        // Hidden line 13 match and Markdown-formatted match are found.
        assert_eq!(
            find(&entries, &needle("needle_token")),
            vec![(10, 1), (11, 1)]
        );
        assert_eq!(find(&entries, &needle("Hidden target")), vec![(10, 1)]);
        // Raw envelope header and session UUID are never indexed in chat search.
        assert!(find(&entries, &needle("secret-uuid-99")).is_empty());
        assert!(find(&entries, &needle("Reply from subagent")).is_empty());
    }

    #[test]
    fn an_answer_that_grew_is_read_again() {
        let answer = |text: &str| {
            let text = text.to_string();
            vec![entry(
                1,
                EntryKind::Text {
                    text,
                    streaming: true,
                },
            )]
        };
        let mut texts = SearchTexts::default();
        let mut count = |entries: &[Entry]| {
            super::find(entries, Path::new("/p"), &[], &needle("kiwi"), &mut texts)
        };
        assert_eq!(count(&answer("one kiwi")), vec![(1, 1)]);
        assert_eq!(count(&answer("one kiwi, two kiwi")), vec![(1, 2)]);
    }

    /// A key of the query costs the search of the texts, not their parsing again.
    #[test]
    #[ignore = "a measure, run by hand"]
    fn a_long_chat_is_searched_between_two_frames() {
        let text = "The **config** reads `CONFIG_PATH` first, then the file.\n\n".repeat(12);
        let entries: Vec<Entry> = (0..4000)
            .map(|id| {
                entry(
                    id,
                    EntryKind::Text {
                        text: text.clone(),
                        streaming: false,
                    },
                )
            })
            .collect();
        let mut texts = SearchTexts::default();
        for query in ["c", "co", "con", "conf"] {
            let since = std::time::Instant::now();
            let found = super::find(&entries, Path::new("/p"), &[], &needle(query), &mut texts);
            eprintln!("{query}: {} entries, {:?}", found.len(), since.elapsed());
        }
    }
}
