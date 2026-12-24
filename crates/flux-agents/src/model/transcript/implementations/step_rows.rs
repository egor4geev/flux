//! The timeline of the agent's steps: which entries stand on it and which share a line.

use std::sync::Arc;

use flux_agent::{Entry, EntryId, EntryKind, Notice, ToolCall, ToolState};

use crate::model::transcript::enums::kin::Kin;
use crate::model::transcript::{Item, StepRow, is_hidden, stopped};

/// A finished run of more lines than this folds into one.
const LONG_RUN: usize = 8;

/// A step stands on the timeline: thinking, commands, reads and searches, the web, the tasks, the
/// skills and other tools' calls. Edits, subagents, pictures, the plan and the agent's questions
/// are cards of their own.
pub(crate) fn is_step(kind: &EntryKind) -> bool {
    match kind {
        EntryKind::Thinking { .. } => true,
        EntryKind::Tool(tool) => !matches!(
            tool.call,
            ToolCall::Edit { .. }
                | ToolCall::Write { .. }
                | ToolCall::NotebookEdit { .. }
                | ToolCall::Subagent { .. }
                | ToolCall::ImageGeneration { .. }
                | ToolCall::AskUserQuestion { .. }
                | ToolCall::ExitPlanMode { .. }
        ),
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

/// The items of the chat: a run of steps is one item, everything else stands by itself. Hidden
/// entries belong to no item and don't break a run; so do the calls the user is asked about, when
/// `cards` show them (not in a subagent's view).
pub(crate) fn chat_items(entries: &[Entry], cards: bool) -> Vec<Item> {
    let mut items: Vec<Item> = Vec::new();
    // The run being gathered: its first and last entries.
    let mut run: Option<(usize, usize)> = None;
    let close = |run: Option<(usize, usize)>, items: &mut Vec<Item>| {
        if let Some((first, last)) = run {
            items.push(match first == last {
                true => Item::Entry(first),
                false => Item::Group {
                    start: first,
                    end: last + 1,
                },
            });
        }
    };
    for (index, entry) in entries.iter().enumerate() {
        if is_hidden(&entry.kind)
            || (cards && is_asked(&entry.kind))
            || is_said_by_the_end(entries, index)
        {
            continue;
        }
        if is_step(&entry.kind) {
            run = Some((run.map_or(index, |(first, _)| first), index));
        } else {
            close(run.take(), &mut items);
            items.push(Item::Entry(index));
        }
    }
    close(run, &mut items);
    items
}

/// The lines of a run of steps, in order. A failed step always has its own: its error shows.
/// `owner` names the plugin of a step.
pub(crate) fn step_rows(
    entries: &[Entry],
    cards: bool,
    owner: &dyn Fn(&Entry) -> Option<Arc<str>>,
) -> Vec<StepRow> {
    let shown: Vec<usize> = (0..entries.len())
        .filter(|index| {
            let kind = &entries[*index].kind;
            is_step(kind) && !is_hidden(kind) && !(cards && is_asked(kind))
        })
        .collect();
    let kin = |index: usize| kin(&entries[index], owner);
    let mut rows = Vec::new();
    let mut at = 0;
    while at < shown.len() {
        let first = kin(shown[at]);
        let mut end = at + 1;
        if !matches!(first, Kin::Thought | Kin::Alone) {
            let mut next = end;
            while next < shown.len() {
                match kin(shown[next]) {
                    // The agent thinks between a plugin's calls: the next call decides.
                    Kin::Thought if matches!(first, Kin::Plugin(_)) => next += 1,
                    other if other == first => {
                        next += 1;
                        end = next;
                    }
                    _ => break,
                }
            }
        }
        let run = shown[at..end].to_vec();
        rows.push(match first {
            _ if run.len() == 1 => StepRow::One(run[0]),
            Kin::Look => StepRow::Looks(run),
            Kin::Tasks => StepRow::Tasks(run),
            Kin::Plugin(_) => StepRow::Plugin(run),
            Kin::Thought | Kin::Alone => StepRow::One(run[0]),
        });
        at = end;
    }
    rows
}

fn kin(entry: &Entry, owner: &dyn Fn(&Entry) -> Option<Arc<str>>) -> Kin {
    let EntryKind::Tool(tool) = &entry.kind else {
        return Kin::Thought;
    };
    let quiet = matches!(
        tool.state,
        ToolState::Done | ToolState::Running | ToolState::Streaming
    ) && tool
        .result
        .as_ref()
        .is_none_or(|result| !result.is_error && result.images.is_empty());
    if !quiet {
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

/// A run that folds into one line once it is over.
pub(crate) fn is_long_run(rows: &[StepRow]) -> bool {
    rows.len() > LONG_RUN
}

/// The line stays in sight when its run folds: something went wrong in it, runs or waits.
pub(crate) fn stands_out(row: &StepRow, entries: &[Entry]) -> bool {
    row.entries().iter().any(|index| {
        let EntryKind::Tool(tool) = &entries[*index].kind else {
            return false;
        };
        tool.state != ToolState::Done
            || tool
                .result
                .as_ref()
                .is_some_and(|result| result.is_error || !result.images.is_empty())
            || matches!(
                tool.call,
                ToolCall::Command {
                    background: true,
                    ..
                }
            )
    })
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
                Item::Group { start: 0, end: 5 },
                Item::Entry(5),
                Item::Entry(6)
            ]
        );
        let index = item_index(&entries, &items);
        assert_eq!((index[&2], index[&5], index[&7]), (0, 0, 2));
    }

    #[test]
    fn edits_and_questions_stand_by_themselves() {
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
            [Item::Entry(0), Item::Entry(1), Item::Entry(2)]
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
        assert_eq!(chat_items(&entries, true), [Item::Entry(0)]);
        assert_eq!(step_rows(&entries, true, &|_| None), [StepRow::One(0)]);
        // A subagent's view has no cards: its calls say themselves that they wait.
        assert_eq!(
            chat_items(&entries, false),
            [Item::Group { start: 0, end: 2 }, Item::Entry(2)]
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
        assert_eq!(chat_items(&says, true), [Item::Entry(0), Item::Entry(2)]);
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
        let rows = step_rows(&entries, true, &|_| None);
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
        assert!(stands_out(&rows[3], &entries) && !stands_out(&rows[0], &entries));
        assert!(!is_long_run(&rows));
    }

    #[test]
    fn a_plugin_s_steps_share_a_line_with_the_thoughts_between_them() {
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
        let entries = [
            thought(1),
            call(2),
            thought(3),
            call(4),
            thought(5),
            read(6),
        ];
        assert_eq!(
            step_rows(&entries, true, &owner),
            [
                StepRow::One(0),
                StepRow::Plugin(vec![1, 2, 3]),
                StepRow::One(4),
                StepRow::One(5),
            ]
        );
    }
}
