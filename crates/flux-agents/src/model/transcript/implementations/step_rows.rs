//! The timeline of the agent's steps: which entries stand on it and which share a line.

use std::sync::Arc;

use flux_agent::{Entry, EntryId, EntryKind, Notice, ToolCall, ToolState};

use crate::model::transcript::enums::kin::Kin;
use crate::model::transcript::{Item, StepRow, blocked_by, is_hidden, stopped};

/// A tool action shares the outer disclosure with adjacent actions. Questions, plans and
/// outstanding permission requests stay on their own cards, including in a subagent's view.
pub(in crate::model::transcript) fn is_action(kind: &EntryKind) -> bool {
    matches!(kind, EntryKind::Tool(tool)
        if tool.state != ToolState::Waiting
            && !matches!(tool.call, ToolCall::AskUserQuestion { .. } | ToolCall::ExitPlanMode { .. })
            && blocked_by(tool).is_none())
}

/// A step stands on the timeline: thinking, commands, reads and searches, the web, the tasks, the
/// skills and other tools' calls. Edits, subagents, pictures, the plan, the agent's questions and a
/// run Flux has blocked are cards of their own.
pub(crate) fn is_step(kind: &EntryKind) -> bool {
    match kind {
        EntryKind::Thinking { .. } => true,
        EntryKind::Tool(tool) => {
            !matches!(
                tool.call,
                ToolCall::Edit { .. }
                    | ToolCall::Write { .. }
                    | ToolCall::NotebookEdit { .. }
                    | ToolCall::Subagent { .. }
                    | ToolCall::ImageGeneration { .. }
                    | ToolCall::AskUserQuestion { .. }
                    | ToolCall::ExitPlanMode { .. }
            ) && blocked_by(tool).is_none()
        }
        _ => false,
    }
}

/// A call the user is asked about: its card under the conversation says everything, the
/// conversation gets it once it is answered. The agent's questions and its plan never show before.
fn is_asked(kind: &EntryKind) -> bool {
    let EntryKind::Tool(tool) = kind else {
        return false;
    };
    match tool.state {
        ToolState::Waiting => true,
        ToolState::Streaming | ToolState::Running => matches!(
            tool.call,
            ToolCall::AskUserQuestion { .. } | ToolCall::ExitPlanMode { .. }
        ),
        _ => false,
    }
}

/// The note of a stop right before the end of its turn, which says the same with the time the turn
/// took. The note stays for an agent that gives no reason, and in a conversation read from disk.
fn is_said_by_the_end(entries: &[Entry], index: usize) -> bool {
    matches!(entries[index].kind, EntryKind::Notice(Notice::Interrupted))
        && entries[index + 1..]
            .iter()
            .find(|entry| !is_hidden(&entry.kind))
            .is_some_and(
                |next| matches!(&next.kind, EntryKind::TurnEnd(summary) if stopped(summary)),
            )
}

/// Even a single action gets a group keyed by its first entry. Appending a streamed action
/// keeps that key. Blank entries do not interrupt a run, but visible thoughts and messages do.
pub(crate) fn chat_items(entries: &[Entry], cards: bool) -> Vec<Item> {
    let mut items = Vec::new();
    let mut run: Option<(usize, usize)> = None;
    for (index, entry) in entries.iter().enumerate() {
        if is_hidden(&entry.kind) || is_said_by_the_end(entries, index) {
            continue;
        }
        if is_action(&entry.kind) {
            run = Some((run.map_or(index, |(start, _)| start), index + 1));
            continue;
        }
        if let Some((start, end)) = run.take() {
            items.push(Item::Group { start, end });
        }
        if !(cards && is_asked(&entry.kind)) {
            items.push(Item::Entry(index));
        }
    }
    if let Some((start, end)) = run {
        items.push(Item::Group { start, end });
    }
    items
}

/// The lines of a run of steps, in order. A failed step always has its own: its error shows.
/// `owner` names the plugin of a step.
pub(crate) fn step_rows(
    entries: &[Entry],
    owner: &dyn Fn(&Entry) -> Option<Arc<str>>,
) -> Vec<StepRow> {
    let shown: Vec<usize> = (0..entries.len())
        .filter(|index| is_action(&entries[*index].kind))
        .collect();
    let kin = |index: usize| kin(&entries[index], owner);
    let mut rows = Vec::new();
    let mut at = 0;
    while at < shown.len() {
        let first = kin(shown[at]);
        let mut end = at + 1;
        if first != Kin::Alone {
            while end < shown.len() && kin(shown[end]) == first {
                end += 1;
            }
        }
        let run = &shown[at..end];
        rows.push(match first {
            _ if run.len() == 1 => StepRow::One(run[0]),
            Kin::Look => StepRow::Looks(run.to_vec()),
            Kin::Tasks => StepRow::Tasks(run.to_vec()),
            Kin::Plugin(_) => StepRow::Plugin(run.to_vec()),
            Kin::Alone => StepRow::One(run[0]),
        });
        at = end;
    }
    rows
}

fn kin(entry: &Entry, owner: &dyn Fn(&Entry) -> Option<Arc<str>>) -> Kin {
    let EntryKind::Tool(tool) = &entry.kind else {
        return Kin::Alone;
    };
    let quiet = matches!(
        tool.state,
        ToolState::Done | ToolState::Running | ToolState::Streaming
    ) && tool
        .result
        .as_ref()
        .is_none_or(|result| !result.is_error && result.images.is_empty());
    if !quiet || !is_step(&entry.kind) {
        return Kin::Alone;
    }
    if let Some(plugin) = owner(entry) {
        return Kin::Plugin(plugin);
    }
    match tool.call {
        ToolCall::Read { .. } | ToolCall::Search { .. } | ToolCall::Glob { .. } => Kin::Look,
        ToolCall::TaskCreate { .. } | ToolCall::TaskUpdate { .. } => Kin::Tasks,
        _ => Kin::Alone,
    }
}

impl StepRow {
    /// The entries of the line, by their indices.
    pub(crate) fn entries(&self) -> &[usize] {
        match self {
            StepRow::One(index) => std::slice::from_ref(index),
            StepRow::Looks(run) | StepRow::Tasks(run) | StepRow::Plugin(run) => run,
        }
    }

    /// The first entry of the line: what its disclosure goes by.
    pub(crate) fn lead(&self, entries: &[Entry]) -> EntryId {
        entries[self.entries()[0]].id
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::time::Instant;

    use flux_agent::ToolEntry;
    use serde_json::json;

    use super::*;
    use crate::model::transcript::item_index;

    fn step(id: EntryId, name: &str, call: ToolCall) -> Entry {
        Entry {
            id,
            kind: EntryKind::Tool(Box::new(ToolEntry {
                started: Instant::now(),
                tool_use_id: format!("t{id}"),
                name: name.into(),
                call,
                input: json!({}),
                state: ToolState::Done,
                result: None,
                children: Vec::new(),
                task: None,
            })),
        }
    }

    fn read(id: EntryId) -> Entry {
        let call = ToolCall::Read {
            path: PathBuf::from(format!("/p/{id}.rs")),
            offset: None,
            limit: None,
        };
        step(id, "Read", call)
    }

    fn command(id: EntryId, background: bool) -> Entry {
        let call = ToolCall::Command {
            command: "cargo test".into(),
            description: None,
            background,
        };
        step(id, "Bash", call)
    }

    fn text(id: EntryId, text: &str) -> Entry {
        let kind = EntryKind::Text {
            text: text.into(),
            streaming: false,
        };
        Entry { id, kind }
    }

    fn thought(id: EntryId) -> Entry {
        let kind = EntryKind::Thinking {
            text: "Let me see.".into(),
            tokens: 3,
            streaming: false,
            duration: None,
            started: Instant::now(),
        };
        Entry { id, kind }
    }

    fn with_state(mut entry: Entry, state: ToolState) -> Entry {
        if let EntryKind::Tool(tool) = &mut entry.kind {
            tool.state = state;
        }
        entry
    }

    #[test]
    fn a_run_of_steps_is_one_item_until_the_agent_speaks() {
        let entries = [
            thought(1),
            read(2),
            text(3, ""),
            command(4, false),
            with_state(command(5, true), ToolState::Failed),
            text(6, "Done."),
            read(7),
        ];
        let items = chat_items(&entries, true);
        assert_eq!(
            items,
            [
                Item::Entry(0),
                Item::Group { start: 1, end: 5 },
                Item::Entry(5),
                Item::Group { start: 6, end: 7 }
            ]
        );
        let index = item_index(&entries, &items);
        assert_eq!((index[&2], index[&5], index[&7]), (1, 1, 3));
    }

    #[test]
    fn edits_share_the_group_with_other_actions() {
        let edit = step(
            2,
            "Edit",
            ToolCall::Edit {
                path: "/p/a.rs".into(),
                old: "a".into(),
                new: "b".into(),
                replace_all: false,
            },
        );
        let entries = [read(1), edit, read(3)];
        assert_eq!(
            chat_items(&entries, true),
            [Item::Group { start: 0, end: 3 }]
        );
    }

    #[test]
    fn what_waits_for_an_answer_shows_only_on_its_card() {
        let waiting = with_state(command(2, false), ToolState::Waiting);
        let plan = ToolCall::ExitPlanMode {
            plan: "1. Read".into(),
        };
        let plan = with_state(step(3, "ExitPlanMode", plan), ToolState::Running);
        let entries = [read(1), waiting, plan];
        assert_eq!(
            chat_items(&entries, true),
            [Item::Group { start: 0, end: 1 }]
        );
        assert_eq!(step_rows(&entries, &|_| None), [StepRow::One(0)]);
        // A subagent's view has no cards: its calls say themselves that they wait.
        assert_eq!(
            chat_items(&entries, false),
            [
                Item::Group { start: 0, end: 1 },
                Item::Entry(1),
                Item::Entry(2)
            ]
        );
    }

    #[test]
    fn a_stop_has_one_line() {
        let note = |id| Entry {
            id,
            kind: EntryKind::Notice(Notice::Interrupted),
        };
        let end = |id, reason: Option<&str>| Entry {
            id,
            kind: EntryKind::TurnEnd(flux_agent::TurnSummary {
                duration: std::time::Duration::from_secs(2),
                cost_usd: 0.,
                is_error: true,
                reason: reason.map(str::to_string),
                errors: Vec::new(),
                new_lsp_errors: None,
            }),
        };
        let says = [read(1), note(2), end(3, Some("aborted_streaming"))];
        assert_eq!(
            chat_items(&says, true),
            [Item::Group { start: 0, end: 1 }, Item::Entry(2)]
        );
        // The end doesn't tell why, or there is none (yet): the note does.
        let silent = [note(1), end(2, None)];
        assert_eq!(chat_items(&silent, true), [Item::Entry(0), Item::Entry(1)]);
        assert_eq!(chat_items(&[note(1)], true), [Item::Entry(0)]);
    }

    #[test]
    fn reads_in_a_row_share_a_line_and_a_failed_one_keeps_its_own() {
        let entries = [
            read(1),
            read(2),
            command(3, false),
            read(4),
            with_state(read(5), ToolState::Failed),
            read(6),
        ];
        let rows = step_rows(&entries, &|_| None);
        assert_eq!(
            rows,
            [
                StepRow::Looks(vec![0, 1]),
                StepRow::One(2),
                StepRow::One(3),
                StepRow::One(4),
                StepRow::One(5),
            ]
        );
        assert_eq!(rows[0].lead(&entries), 1);
    }

    #[test]
    fn visible_thoughts_split_plugin_actions() {
        let call = |id: EntryId| {
            let call = ToolCall::Mcp {
                server: "flux".into(),
                tool: "chats".into(),
            };
            step(id, "mcp__flux__fluxgram_chats", call)
        };
        let owner = |entry: &Entry| match &entry.kind {
            EntryKind::Tool(tool) if tool.name.contains("fluxgram") => {
                Some(Arc::from("flux.fluxgram"))
            }
            _ => None,
        };
        let entries = [thought(1), call(2), thought(3), call(4), call(5), read(6)];
        assert_eq!(
            chat_items(&entries, true),
            [
                Item::Entry(0),
                Item::Group { start: 1, end: 2 },
                Item::Entry(2),
                Item::Group { start: 3, end: 6 }
            ]
        );
        assert_eq!(
            step_rows(&entries[3..], &owner),
            [StepRow::Plugin(vec![0, 1]), StepRow::One(2)]
        );
    }

    #[test]
    fn streaming_and_reloaded_actions_keep_their_lead_and_nested_index() {
        let mut agent = step(
            3,
            "Agent",
            ToolCall::Subagent {
                description: "Review".into(),
                subagent_type: None,
                prompt: String::new(),
                background: false,
            },
        );
        if let EntryKind::Tool(tool) = &mut agent.kind {
            tool.children.push(read(4));
        }
        for state in [
            ToolState::Streaming,
            ToolState::Running,
            ToolState::Done,
            ToolState::Failed,
        ] {
            let entries = [
                with_state(command(1, false), state),
                text(2, ""),
                agent.clone(),
            ];
            for cards in [true, false] {
                assert_eq!(
                    chat_items(&entries[..1], cards),
                    [Item::Group { start: 0, end: 1 }]
                );
                let items = chat_items(&entries, cards);
                assert_eq!(items, [Item::Group { start: 0, end: 3 }]);
                assert_eq!(item_index(&entries, &items)[&4], 0);
            }
        }
    }

    #[test]
    fn questions_turn_failures_and_messages_break_action_runs() {
        let question = step(2, "Ask", ToolCall::AskUserQuestion { questions: vec![] });
        let error = Entry {
            id: 4,
            kind: EntryKind::Notice(Notice::Error {
                kind: "api".into(),
                text: "Offline".into(),
            }),
        };
        let entries = [
            read(1),
            question,
            command(3, false),
            error,
            read(5),
            text(6, "Done"),
        ];
        assert_eq!(
            chat_items(&entries, true),
            [
                Item::Group { start: 0, end: 1 },
                Item::Entry(1),
                Item::Group { start: 2, end: 3 },
                Item::Entry(3),
                Item::Group { start: 4, end: 5 },
                Item::Entry(5)
            ]
        );
    }

    #[test]
    fn counts_calls_distinct_files_and_failures_across_providers() {
        use crate::model::transcript::ActionSummary;
        use flux_agent::{AgentId, FileDiff, Session, ToolResult};
        let model = Session::new(AgentId::from("codex"), "/p".into());
        let mut patch = step(
            3,
            "Edit",
            ToolCall::Other {
                title: "Edit".into(),
            },
        );
        if let EntryKind::Tool(tool) = &mut patch.kind {
            tool.input = json!({"paths":["1.rs","/p/2.rs"]});
        }
        let mut failed = command(4, false);
        if let EntryKind::Tool(tool) = &mut failed.kind {
            tool.result = Some(ToolResult {
                text: String::new(),
                is_error: false,
                images: vec![],
                diffs: vec![
                    FileDiff {
                        path: "/p/2.rs".into(),
                        old_text: None,
                        new_text: String::new(),
                    },
                    FileDiff {
                        path: "/p/3.rs".into(),
                        old_text: None,
                        new_text: String::new(),
                    },
                ],
                structured: Some(json!({"exitCode":1})),
            });
        }
        let mcp = step(
            5,
            "lookup",
            ToolCall::Mcp {
                server: "files".into(),
                tool: "lookup".into(),
            },
        );
        let entries = [
            read(1),
            text(2, ""),
            patch,
            failed,
            with_state(mcp, ToolState::Failed),
            with_state(command(6, false), ToolState::Streaming),
        ];
        assert_eq!(
            ActionSummary::for_run(&model, &entries),
            ActionSummary {
                actions: 5,
                files: 3,
                errors: 2,
                running: true
            }
        );
    }
}
