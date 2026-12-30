use crate::model::session::{Entry, EntryKind, Session};

impl Session {
    /// The number of the entry the turn that ends at the entry number `end` begins with: the next
    /// after the turn before it. The saved conversation read in is over by then too — not every
    /// agent's history marks where its turns ended, and what was changed back then isn't this
    /// turn's to show or to roll back.
    pub fn turn_start(&self, end: usize) -> usize {
        self.entries[..end]
            .iter()
            .rposition(|entry| {
                matches!(entry.kind, EntryKind::TurnEnd(_)) || Some(entry.id) == self.history_end
            })
            .map_or(0, |index| index + 1)
    }

    /// Whether the agent has the conversation: it was read from there, or a turn of it has
    /// finished. An agent ended in the first turn may have saved nothing.
    pub fn is_saved(&self) -> bool {
        let finished =
            |entry: &Entry| matches!(&entry.kind, EntryKind::TurnEnd(turn) if !turn.is_error);
        self.history_end.is_some() || self.entries.iter().any(finished)
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::time::Duration;

    use serde_json::json;

    use super::*;
    use crate::{AgentEvent, AgentId, FileDiff, ToolCall, ToolResult, ToolState, TurnSummary};

    fn edit(session: &mut Session, id: &str, file: &str) {
        session.apply_event(AgentEvent::ToolStart {
            tool_use_id: id.into(),
            parent: None,
            name: "edit_file".into(),
            input: json!({}),
            call: ToolCall::Command {
                command: "edit".into(),
                description: None,
                background: false,
            },
            state: ToolState::Running,
            activity_label: None,
        });
        session.apply_event(AgentEvent::ToolUpdate {
            tool_use_id: id.into(),
            state: Some(ToolState::Done),
            input: None,
            call: None,
            result: Some(ToolResult {
                text: String::new(),
                is_error: false,
                images: Vec::new(),
                diffs: vec![FileDiff {
                    path: PathBuf::from(file),
                    old_text: Some("before\n".into()),
                    new_text: "after\n".into(),
                }],
                structured: None,
            }),
            task: None,
        });
    }

    fn end_turn(session: &mut Session) -> u64 {
        session.apply_event(AgentEvent::TurnFinished(TurnSummary {
            duration: Duration::from_millis(10),
            cost_usd: 0.0,
            is_error: false,
            reason: None,
            errors: Vec::new(),
            new_lsp_errors: None,
        }));
        session.entries.last().unwrap().id
    }

    #[test]
    fn the_saved_conversation_s_edits_are_not_the_next_turn_s() {
        let new = || Session::new(AgentId::from("gemini"), PathBuf::from("/work"));
        // A history as Gemini's and ChatGPT's: edits, no ends of turns.
        let mut history = new();
        history.push_user_message("Fix it".into(), vec![], None);
        edit(&mut history, "old", "/work/old.rs");
        history.finish_restore();

        let mut session = new();
        session.prepend_history(history);
        session.push_user_message("What did you do?".into(), vec![], None);
        session.apply_event(AgentEvent::TextDelta("Fixed it.".into()));
        let end = end_turn(&mut session);
        assert!(session.turn_changes(end).is_empty());
        assert!(session.turn_restores(end).is_empty());

        // The turns after it are told apart as always.
        session.push_user_message("Once more".into(), vec![], None);
        edit(&mut session, "new", "/work/new.rs");
        let end = end_turn(&mut session);
        let restores = session.turn_restores(end);
        assert_eq!(restores.len(), 1);
        assert_eq!(restores[0].path, PathBuf::from("/work/new.rs"));
        assert_eq!(session.turn_changes(end).len(), 1);
    }

    #[test]
    fn a_conversation_is_saved_once_a_turn_has_finished() {
        let new = || Session::new(AgentId::from("gemini"), PathBuf::from("/work"));
        let mut session = new();
        session.push_user_message("Fix it".into(), vec![], None);
        assert!(!session.is_saved());
        // Stopped by force in its first turn: the agent may have written nothing.
        session.apply_event(AgentEvent::TurnFinished(TurnSummary {
            duration: Duration::ZERO,
            cost_usd: 0.0,
            is_error: true,
            reason: Some("aborted_tools".into()),
            errors: Vec::new(),
            new_lsp_errors: None,
        }));
        assert!(!session.is_saved());
        session.push_user_message("Again".into(), vec![], None);
        end_turn(&mut session);
        assert!(session.is_saved());

        // Read from the agent's own history, which marks no ends of turns.
        let mut history = new();
        history.push_user_message("Fix it".into(), vec![], None);
        history.finish_restore();
        let mut session = new();
        session.prepend_history(history);
        assert!(session.is_saved());
    }
}
