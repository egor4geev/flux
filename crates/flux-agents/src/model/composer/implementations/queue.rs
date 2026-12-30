use flux_agent::session::{Entry, EntryKind, UserEntry};
use flux_agent::{Status, UserInput};

use crate::model::composer::{QueueFate, QueuedMessage};
use crate::model::transcript::{bubble_shown, leading_attachments};

/// How much of a waiting message its row reads.
const PREVIEW_CHARS: usize = 200;

/// The user's messages waiting for the turn to end, in their order. Another agent's message is
/// not the user's to change: it stays in the conversation only.
pub(crate) fn queued_messages(entries: &[Entry]) -> Vec<QueuedMessage> {
    // They stay at the tail of the conversation.
    let mut queued: Vec<QueuedMessage> = entries
        .iter()
        .rev()
        .map_while(|entry| match &entry.kind {
            EntryKind::User(user) => Some(user),
            _ => None,
        })
        .filter(|user| user.queued && !user.cancelled && user.sender.is_none())
        .filter_map(queued_message)
        .collect();
    queued.reverse();
    queued
}

fn queued_message(user: &UserEntry) -> Option<QueuedMessage> {
    let (attachments, text) = leading_attachments(&user.text);
    let words = match text.trim().is_empty() {
        true => attachments.first().map_or("", |block| block.label),
        false => text,
    };
    Some(QueuedMessage {
        uuid: user.uuid.clone()?,
        preview: one_line(&bubble_shown(words)),
        pictures: user.images.len(),
        input: UserInput {
            text: user.text.clone(),
            images: user.images.clone(),
            priority: None,
        },
    })
}

fn one_line(text: &str) -> String {
    let mut line = String::new();
    for word in text.split_whitespace() {
        if !line.is_empty() {
            line.push(' ');
        }
        line.push_str(word);
        if line.chars().count() > PREVIEW_CHARS {
            return line.chars().take(PREVIEW_CHARS).collect();
        }
    }
    line
}

/// What became of the message `uuid` the field asked back. A stopped agent reads nothing more.
pub(crate) fn queue_fate(entries: &[Entry], status: &Status, uuid: &str) -> QueueFate {
    let user = entries.iter().rev().find_map(|entry| match &entry.kind {
        EntryKind::User(user) if user.uuid.as_deref() == Some(uuid) => Some(user),
        _ => None,
    });
    match user {
        Some(user) if user.cancelled => QueueFate::Out,
        Some(user) if user.queued && matches!(status, Status::Exited { .. }) => QueueFate::Out,
        Some(user) if user.queued => QueueFate::Waiting,
        _ => QueueFate::Gone,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn user(uuid: &str, text: &str, queued: bool) -> UserEntry {
        UserEntry {
            uuid: Some(uuid.into()),
            sender: None,
            text: text.into(),
            images: Vec::new(),
            queued,
            cancelled: false,
            at: None,
        }
    }

    fn entries(users: Vec<UserEntry>) -> Vec<Entry> {
        users
            .into_iter()
            .enumerate()
            .map(|(id, user)| Entry {
                id: id as u64,
                kind: EntryKind::User(user),
            })
            .collect()
    }

    #[test]
    fn the_queue_lists_waiting_messages_in_their_order() {
        let mut taken = user("c", "Taken back", true);
        taken.cancelled = true;
        let list = entries(vec![
            user("a", "Going on", false),
            user("b", "Then\n\n  run the tests", true),
            taken,
            user("d", "", true),
            user("e", "so:\n```\nlet a = 1;\n```", true),
        ]);
        let queue = queued_messages(&list);
        let shown: Vec<_> = queue
            .iter()
            .map(|message| (message.uuid.as_str(), message.preview.as_str()))
            .collect();
        assert_eq!(
            shown,
            [
                ("b", "Then run the tests"),
                ("d", ""),
                ("e", "so: let a = 1;")
            ]
        );
        assert_eq!(queue[0].input.text, "Then\n\n  run the tests");
    }

    #[test]
    fn a_plugins_text_is_named_by_its_label() {
        let text = "<attachment name=\"FLUX-1\">\nbody\n</attachment>";
        let alone = queued_messages(&entries(vec![user("a", text, true)]));
        assert_eq!(alone[0].preview, "FLUX-1");
        let with_words = format!("{text}\n\nFix it");
        let queue = queued_messages(&entries(vec![user("a", &with_words, true)]));
        assert_eq!(queue[0].preview, "Fix it");
    }

    #[test]
    fn a_long_message_is_cut() {
        let text = "слово ".repeat(100);
        let queue = queued_messages(&entries(vec![user("a", &text, true)]));
        assert_eq!(queue[0].preview.chars().count(), PREVIEW_CHARS);
    }

    #[test]
    fn a_message_asked_back_is_out_only_when_the_agent_says_so() {
        let fate = |user: UserEntry, status: Status| queue_fate(&entries(vec![user]), &status, "a");
        assert_eq!(fate(user("a", "x", true), Status::Idle), QueueFate::Waiting);
        let mut cancelled = user("a", "x", false);
        cancelled.cancelled = true;
        assert_eq!(fate(cancelled, Status::Idle), QueueFate::Out);
        // Its turn began meanwhile: the text must not come back a second time.
        assert_eq!(fate(user("a", "x", false), Status::Idle), QueueFate::Gone);
        let exited = Status::Exited { code: None };
        assert_eq!(fate(user("a", "x", true), exited), QueueFate::Out);
        assert_eq!(fate(user("b", "x", true), Status::Idle), QueueFate::Gone);
    }
}
