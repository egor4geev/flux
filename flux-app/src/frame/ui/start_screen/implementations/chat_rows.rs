//! The chats of «Continue»: the live ones of the open windows and the saved ones of the recent
//! projects, one row for each, the latest first.

use std::path::PathBuf;
use std::time::SystemTime;

use gpui::{App, Context, Entity};

use crate::agents::console::SessionRef;
use crate::agents::status::{GlanceState, glance};
use crate::agents::{AgentStore, ConsoleItem};
use crate::frame::ui::start_screen::{ChatRow, ChatState, StartPage};

/// How many chats the list shows.
const SHOWN: usize = 6;

impl StartPage {
    pub(in crate::frame::ui::start_screen) fn rebuild_chats(&mut self, cx: &mut Context<Self>) {
        let mut rows = store_chats(self.root(cx), &self.store, cx);
        for (root, store) in &self.others {
            rows.extend(store_chats(Some(root.clone()), store, cx));
        }
        let saved = self.saved.iter().map(|(root, saved)| {
            row_of(Some(root.clone()), SessionRef::Saved(saved.clone()), cx).into_iter()
        });
        rows.extend(saved.flatten());
        self.chats = latest(rows);
        self.row = self.row.min(self.row_count().saturating_sub(1));
    }
}

/// The chats of an open project: its console's and its history's.
fn store_chats(root: Option<PathBuf>, store: &Entity<AgentStore>, cx: &App) -> Vec<ChatRow> {
    let agents = store.read(cx);
    let live = agents.console(cx).into_iter().map(|item| match item {
        ConsoleItem::Live(session) => SessionRef::Live(session),
        ConsoleItem::Unloaded(saved) => SessionRef::Saved(saved),
    });
    let saved = agents
        .saved_sessions()
        .unwrap_or_default()
        .iter()
        .filter(|saved| !agents.is_archived(&saved.id))
        .cloned()
        .map(SessionRef::Saved);
    live.chain(saved)
        .filter_map(|chat| {
            let mut row = row_of(root.clone(), chat, cx)?;
            if let SessionRef::Live(session) = &row.chat {
                row.at = agents.last_worked(session, cx);
            }
            Some(row)
        })
        .collect()
}

/// A chat's row; `None` — a draft with nothing said, a subagent's own chat.
fn row_of(root: Option<PathBuf>, chat: SessionRef, cx: &App) -> Option<ChatRow> {
    let (id, agent, title, state, at) = match &chat {
        SessionRef::Live(session) => {
            let session = session.read(cx);
            if session.is_draft() || session.is_subagent() || session.is_flow() {
                return None;
            }
            let state = match glance(session.model()).state {
                GlanceState::Waiting => ChatState::Waiting,
                GlanceState::Starting | GlanceState::Working => ChatState::Working,
                GlanceState::Failed => ChatState::Failed,
                GlanceState::Idle | GlanceState::Stopped => ChatState::Done,
            };
            (
                session.session_id().map(str::to_string),
                session.agent_id().as_str().to_string(),
                session.title(),
                state,
                None,
            )
        }
        SessionRef::Saved(saved) => (
            Some(saved.id.clone()),
            saved.agent_id.as_str().to_string(),
            saved.title.clone().into(),
            ChatState::Saved,
            Some(saved.modified),
        ),
    };
    Some(ChatRow {
        root,
        chat,
        id,
        agent,
        title,
        state,
        at,
    })
}

/// One row for each chat (the first one with its id: live rows go before the saved ones), what
/// waits for the user first, then the latest.
fn latest(rows: Vec<ChatRow>) -> Vec<ChatRow> {
    let mut kept: Vec<ChatRow> = Vec::new();
    for row in rows {
        if row.id.is_none() || kept.iter().all(|known| known.id != row.id) {
            kept.push(row);
        }
    }
    // Something at work has no time of its own yet: it is now.
    let now = SystemTime::now();
    kept.sort_by_key(|row| {
        (
            row.state != ChatState::Waiting,
            std::cmp::Reverse(row.at.unwrap_or(now)),
        )
    });
    kept.truncate(SHOWN);
    kept
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use flux_agent::{AgentId, SavedSession};

    use super::*;

    fn row(id: &str, minutes: u64, state: ChatState) -> ChatRow {
        let modified = SystemTime::now() - Duration::from_secs(minutes * 60);
        ChatRow {
            root: Some("/p".into()),
            chat: SessionRef::Saved(SavedSession {
                agent_id: AgentId::new("claude"),
                id: id.into(),
                title: id.into(),
                prompt: None,
                branch: None,
                modified,
                size: None,
                path: None,
            }),
            id: Some(id.into()),
            agent: "claude".into(),
            title: id.to_string().into(),
            state,
            at: Some(modified),
        }
    }

    #[test]
    fn a_chat_shows_once_and_the_latest_go_first() {
        let shown = latest(vec![
            row("old", 60, ChatState::Done),
            row("asks", 90, ChatState::Waiting),
            row("new", 5, ChatState::Saved),
            row("old", 61, ChatState::Saved),
        ]);
        let ids: Vec<_> = shown.iter().filter_map(|row| row.id.as_deref()).collect();
        assert_eq!(ids, ["asks", "new", "old"]);
        // The live row stayed, not its record in the history.
        assert_eq!(shown[2].state, ChatState::Done);
    }

    #[test]
    fn the_list_is_short() {
        let many = (0..20)
            .map(|n| row(&n.to_string(), n, ChatState::Saved))
            .collect();
        assert_eq!(latest(many).len(), SHOWN);
    }
}
