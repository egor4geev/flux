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
        page: &[serde_json::Value],
    ) -> bool {
        let mut changed = false;
        let Some(offset) = page.first().and_then(|v| v["index"].as_u64()) else {
            return false;
        };
        for ((index, (role, raw, _)), item) in messages(&model.entries)
            .enumerate()
            .skip(offset as usize)
            .zip(page)
        {
            if role != "assistant" {
                continue;
            }
            let start = item["char_offset"].as_u64().unwrap_or_default() as usize;
            let begin = raw.char_indices().nth(start).map_or(raw.len(), |(i, _)| i);
            let Some(slice) = item["text"].as_str() else {
                continue;
            };
            if !raw[begin..].starts_with(slice) {
                continue;
            }
            let text = raw[..begin + slice.len()].trim();
            if text.is_empty() {
                continue;
            }
            let prior = self.receipts.get(child).and_then(|r| r.get(&index));
            let prefix = raw[..begin].trim();
            // A jump forward never acknowledges a gap. Rereading an earlier page must not
            // shorten an existing receipt unless the child actually rewrote its answer.
            if let Some((count, hash)) = prior {
                let whole = raw.trim();
                let end = whole
                    .char_indices()
                    .nth(*count)
                    .map_or(whole.len(), |(i, _)| i);
                if fingerprint(&whole[..end]) == *hash {
                    if text.len() <= end || prefix.len() > end {
                        continue;
                    }
                } else if !prefix.is_empty() {
                    continue;
                }
            } else if !prefix.is_empty() {
                continue;
            }
            let receipt = (text.chars().count(), fingerprint(text));
            let read = self.receipts.entry(child.to_owned()).or_default();
            changed |= read.insert(index, receipt) != Some(receipt);
            if let Some(state) = self.entries.get_mut(parent) {
                let before = state.len();
                state.queue.retain_mut(|letter| {
                    if letter.from_session_id != child || letter.answer != Some(index) {
                        return true;
                    }
                    let whole = raw.trim();
                    if !whole.ends_with(&letter.body) {
                        return true;
                    }
                    let delivered = whole.len() - letter.body.len();
                    if text.len() > delivered {
                        letter.body.drain(..text.len() - delivered);
                    }
                    !letter.body.is_empty()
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
                    if first.foreign.is_none() {
                        first.foreign = next.foreign;
                    }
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
            foreign: None,
            from_session_id: "child".into(),
            from_label: "Review".into(),
            body: text.into(),
            answer: Some(index),
            created_at: SystemTime::now(),
            kind: EnvelopeKind::SubagentReply,
        }
    }

    #[test]
    fn replies_preserve_the_origin_of_external_text() {
        let mut book = MailboxBook::default();
        let mut second = report(2, "Second");
        second.foreign = Some("Research".into());
        book.entries
            .entry("parent".into())
            .or_default()
            .enqueue(second);
        let batch = book.batch_replies("parent", report(1, "First"));
        assert_eq!(batch.foreign.as_deref(), Some("Research"));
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
        let (page, _) = crate::tools::messages(&session, 0, 1, 0).unwrap();
        assert!(book.record_page("parent", "draft", &session, &page));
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
    fn paged_reports_only_acknowledge_the_contiguous_prefix() {
        let mut session = Session::new(AgentId::from("gemini"), "/repo".into());
        let body = "🌲Ж\n\"".repeat(2400);
        session.apply_event(AgentEvent::TextCommit {
            text: body.clone(),
            parent: None,
        });
        let mut book = MailboxBook::new();
        let mut seen = String::new();
        let mut start = 0;
        let (skipped, _) = crate::tools::messages(&session, 0, 1, 400).unwrap();
        assert!(!book.record_page("parent", "child", &session, &skipped));
        book.enqueue("parent", report(0, &body), TargetAvailability::Busy);
        loop {
            let (page, next) = crate::tools::messages(&session, 0, 1, start).unwrap();
            assert!(serde_json::to_string(&page).unwrap().len() < 6144);
            seen.push_str(page[0]["text"].as_str().unwrap());
            book.record_page("parent", "child", &session, &page);
            let mut letter = report(0, &body);
            assert_eq!(book.keep_unread(&mut letter), next.is_some());
            assert_eq!(letter.body, body[seen.len()..]);
            let Some(cursor) = next else { break };
            start = cursor["char_offset"].as_u64().unwrap() as usize;
            assert_eq!(book.queue_len("parent"), 1);
        }
        assert_eq!(body, seen);
        assert_eq!(book.queue_len("parent"), 0);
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
