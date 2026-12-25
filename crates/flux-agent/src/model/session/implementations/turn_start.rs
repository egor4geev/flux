use crate::model::session::{EntryKind, Session};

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
}
