use crate::model::session::{Change, EntryKind, Session, Status, ToolState};

impl Session {
    pub(super) fn apply_idle(&mut self, changes: &mut Vec<Change>) {
        let mut cleared_queue = false;
        for entry in &mut self.entries {
            if let EntryKind::User(user) = &mut entry.kind
                && user.queued
            {
                user.queued = false;
                cleared_queue = true;
            }
        }
        if cleared_queue {
            changes.push(Change::Entries);
            changes.push(Change::Queue);
        }
        if self.status != Status::Idle {
            let finished = self.finish_streams();
            for removed in self.pending.drain(..) {
                changes.push(Change::PendingRemoved(removed.id));
            }
            self.status = Status::Idle;
            if finished && !cleared_queue {
                changes.push(Change::Entries);
            }
            changes.push(Change::Status);
            changes.push(Change::Idle);
        }
    }

    pub(super) fn finish_text(&mut self) -> bool {
        if let Some(id) = self.active_text.take()
            && let Some(entry) = self.entry_mut(id)
            && let EntryKind::Text { streaming, .. } = &mut entry.kind
        {
            return std::mem::replace(streaming, false);
        }
        false
    }

    pub(super) fn finish_thinking(&mut self) -> bool {
        let mut changed = false;
        if let Some(id) = self.active_thinking.take()
            && let Some(entry) = self.entry_mut(id)
            && let EntryKind::Thinking {
                text,
                streaming,
                duration,
                started,
                ..
            } = &mut entry.kind
        {
            if *streaming {
                *duration = Some(started.elapsed());
                changed = true;
            }
            trim_separator(text);
            *streaming = false;
        }
        self.thinking_base = 0;
        changed
    }

    pub(super) fn finish_streaming_blocks(&mut self) -> bool {
        self.finish_text() | self.finish_thinking()
    }

    pub(super) fn finish_streams(&mut self) -> bool {
        let mut changed = self.finish_streaming_blocks();
        for id in std::mem::take(&mut self.streaming_tools) {
            if let Some(entry) = self.entry_mut(id)
                && let EntryKind::Tool(tool) = &mut entry.kind
                && tool.state == ToolState::Streaming
            {
                tool.state = ToolState::Interrupted;
                changed = true;
            }
        }
        changed
    }
}

pub(super) fn trim_separator(text: &mut String) {
    let kept = text.trim_end().len();
    text.truncate(kept);
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use crate::factory::AgentEvent;
    use crate::model::session::{Change, Session};
    use crate::types::AgentId;

    #[test]
    fn message_start_and_idle_report_entries_when_closing_streams() {
        let mut session = Session::draft(AgentId::from("gemini"), PathBuf::from("/tmp/project"));
        session.push_user_message("Hello".into(), vec![], None);
        session.apply_event(AgentEvent::TextDelta("Hello wor".into()));
        let changes = session.apply_event(AgentEvent::MessageStart);
        assert!(
            changes.contains(&Change::Entries),
            "MessageStart closed streaming text without Change::Entries: {changes:?}"
        );

        session.apply_event(AgentEvent::TextDelta("Second part".into()));
        let changes = session.apply_event(AgentEvent::Idle);
        assert!(
            changes.contains(&Change::Entries),
            "Idle closed streaming text without Change::Entries: {changes:?}"
        );
    }
}
