use std::hash::{DefaultHasher, Hash, Hasher};

use flux_agent::Session;

use crate::model::mailbox::{
    Envelope, EnvelopeKind, MailboxBook, format_envelope_prompt, messages,
};

fn fingerprint(text: &str) -> u64 {
    let mut hasher = DefaultHasher::new();
    text.hash(&mut hasher);
    hasher.finish()
}

impl MailboxBook {
    /// Match by message number, never by text alone. A later turn can have the same answer.
    pub(crate) fn record_page(
        &mut self,
        parent: &str,
        child: &str,
        model: &Session,
        offset: usize,
        limit: usize,
    ) -> bool {
        let mut changed = false;
        for (index, (role, text, _)) in messages(&model.entries)
            .enumerate()
            .skip(offset)
            .take(limit)
        {
            let text = text.trim();
            if role != "assistant" || text.is_empty() {
                continue;
            }
            let receipt = (text.chars().count(), fingerprint(text));
            let read = self.receipts.entry(child.to_owned()).or_default();
            changed |= read.insert(index, receipt) != Some(receipt);
            if let Some(state) = self.entries.get_mut(parent) {
                let before = state.len();
                state.queue.retain(|letter| {
                    if letter.from_session_id != child || letter.answer != Some(index) {
                        return true;
                    }
                    !text.ends_with(&letter.body)
                });
                changed |= before != state.len();
            }
        }
        changed
    }

    /// Keep a rewritten final answer intact when it no longer starts with the streamed text.
    pub(crate) fn keep_unread(&self, letter: &mut Envelope) -> bool {
        let Some((count, hash)) = letter
            .answer
            .and_then(|index| self.receipts.get(&letter.from_session_id)?.get(&index))
        else {
            return true;
        };
        let end = letter
            .body
            .char_indices()
            .nth(*count)
            .map_or(letter.body.len(), |(i, _)| i);
        if fingerprint(&letter.body[..end]) == *hash {
            letter.body.drain(..end);
        }
        !letter.body.is_empty()
    }

    /// One wakeup uses one exchange. A task or follow-up always starts a separate turn.
    pub(crate) fn batch_replies(&mut self, target: &str, mut first: Envelope) -> Envelope {
        if first.kind == EnvelopeKind::SubagentReply
            && let Some(state) = self.entries.get_mut(target)
        {
            while state
                .peek()
                .is_some_and(|next| next.kind == EnvelopeKind::SubagentReply)
            {
                if let Some(next) = state.queue.pop_front() {
                    first.body.push_str("\n\n");
                    first.body.push_str(&format_envelope_prompt(&next));
                    first.answer = None;
                }
            }
        }
        first
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::mailbox::TargetAvailability;
    use flux_agent::{AgentEvent, AgentId};
    use std::time::SystemTime;

    fn report(index: usize, text: &str) -> Envelope {
        Envelope {
            from_session_id: "child".into(),
            from_label: "Review".into(),
            body: text.into(),
            answer: Some(index),
            created_at: SystemTime::now(),
            kind: EnvelopeKind::SubagentReply,
        }
    }

    #[test]
    fn only_a_matching_prefix_is_skipped_after_reloading() {
        let mut session = Session::new(AgentId::from("gemini"), "/repo".into());
        let prefix = "Отчёт 📝 | \"a\" | C:\\repo";
        session.apply_event(AgentEvent::TextCommit {
            text: prefix.into(),
            parent: None,
        });
        let mut book = MailboxBook::new();
        assert!(book.record_page("parent", "draft", &session, 0, 1));
        book.bind_draft("draft", "child");
        let saved = serde_json::to_string(&book.receipts).unwrap();
        assert!(!saved.contains("repo"));
        let mut loaded = MailboxBook::new();
        loaded.receipts = serde_json::from_str(&saved).unwrap();
        let mut letter = report(0, &format!("{prefix}\nготово"));
        assert!(loaded.keep_unread(&mut letter));
        assert_eq!(letter.body, "\nготово");
        assert!(!loaded.keep_unread(&mut report(0, prefix)));
        assert!(loaded.keep_unread(&mut report(1, prefix)));
        let mut revision = report(0, "Revised");
        assert!(loaded.keep_unread(&mut revision));
        assert_eq!(revision.body, "Revised");
    }

    #[test]
    fn one_turn_keeps_each_sender_and_stops_before_a_task() {
        let mut book = MailboxBook::new();
        let mut next = report(1, "Second");
        next.from_session_id = "other".into();
        book.enqueue("parent", next, TargetAvailability::Busy);
        let mut task = report(0, "Task");
        task.kind = EnvelopeKind::ParentTask;
        book.enqueue("parent", task, TargetAvailability::Busy);
        let merged = book.batch_replies("parent", report(1, "First"));
        assert_eq!(
            merged.body,
            "First\n\n[Reply from subagent \"Review\" (session other)]\n\nSecond"
        );
        assert_eq!(book.queue_len("parent"), 1);
    }
}
