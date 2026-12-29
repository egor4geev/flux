use crate::agents::{chat::AgentChat, session::AgentSession};
use crate::base::notifications::Notification;
use crate::i18n::tr;
use crate::workspace::{Workspace, library::Library};
use flux_board::{
    Board, BoardCategory, BoardSource, SavedBoardSummary, StoredBoard, gallery::now_unix_seconds,
};
use gpui::{App, Context, Entity};
use std::path::Path;
use std::time::Duration;

impl Workspace {
    fn saved_id(&self, session: &Entity<AgentSession>, board: &str, cx: &App) -> Option<String> {
        if let Some(id) = self
            .library
            .links
            .get(&(session.entity_id(), board.to_owned()))
        {
            return Some(id.clone());
        }
        let chat = session.read(cx);
        let sid = chat.cli_id()?;
        let root = self.root()?;
        cx.global::<Library>()
            .rows
            .iter()
            .find(|(_, s)| {
                s.project == root
                    && s.agent_id == chat.agent_id().as_str()
                    && s.session_id.as_deref() == Some(sid)
                    && s.board_id == board
            })
            .map(|(b, _)| b.id.clone())
    }

    pub(in crate::workspace) fn sync_bookmark(
        &self,
        chat: &Entity<AgentChat>,
        cx: &mut Context<Self>,
    ) {
        let session = chat.read(cx).session();
        let Some(board) = session.read(cx).board_deck().current() else {
            return;
        };
        let id = board.id().to_owned();
        let saved = self.saved_id(session, &id, cx).and_then(|key| {
            cx.global::<Library>()
                .rows
                .iter()
                .find(|(b, _)| b.id == key)
                .map(|(b, _)| (b.title.clone(), b.project_path.is_none()))
        });
        chat.update(cx, |chat, cx| chat.set_board_saved(&id, saved, cx));
    }

    pub(in crate::workspace::library) fn sync_bookmarks(&self, cx: &mut Context<Self>) {
        for chat in self.claude_chats(cx) {
            self.sync_bookmark(&chat, cx);
        }
    }

    pub(in crate::workspace) fn save_page(
        &mut self,
        chat: &Entity<AgentChat>,
        id: &str,
        title: String,
        shared: bool,
        cx: &mut Context<Self>,
    ) {
        let session = chat.read(cx).session().clone();
        let agent = session.read(cx);
        let Some(board) = agent
            .board_deck()
            .current()
            .filter(|b| b.id() == id && b.document().preview().is_none())
        else {
            return;
        };
        let Some(root) = self.root() else {
            self.notify(Notification::error(tr("Couldn’t save the board")), cx);
            return;
        };
        let key = self
            .saved_id(&session, id, cx)
            .unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
        let entry = stored_page(root, agent, board, key.clone(), title, shared);
        flux_base::telemetry::record(flux_base::telemetry::Metric::BoardSave);
        self.library
            .links
            .insert((session.entity_id(), id.into()), key);
        self.save_with_preview(&session, board.clone(), entry, cx);
    }

    /// The agent can finish a data update before the web view has taken its first snapshot.
    fn save_with_preview(
        &self,
        session: &Entity<AgentSession>,
        board: Board,
        entry: StoredBoard,
        cx: &mut Context<Self>,
    ) {
        let png = board.snapshot().cloned();
        if png.is_some() || board.native_failed() {
            self.change_library(true, move |store| store.save(entry, png).map(drop), cx);
            return;
        }
        let rev = board.revision();
        let id = board.id().to_owned();
        let weak = session.downgrade();
        self.change_library_deferred(entry, id, rev, weak, cx);
    }

    fn change_library_deferred(
        &self,
        entry: StoredBoard,
        id: String,
        rev: u64,
        session: gpui::WeakEntity<AgentSession>,
        cx: &mut Context<Self>,
    ) {
        // Enqueue the save now, before later edits, deletes or the app quit barrier.
        // Only the writer waits for the optional preview. A closed window can't lose a save.
        let (tx, rx) = std::sync::mpsc::sync_channel(1);
        self.change_library(
            true,
            move |store| {
                store.save_with_pending_preview(entry, || {
                    rx.recv_timeout(Duration::from_secs(2)).ok()
                })
            },
            cx,
        );
        cx.spawn(async move |_, cx| {
            for _ in 0..16 {
                cx.background_executor()
                    .timer(Duration::from_millis(100))
                    .await;
                let Ok(Some(image)) =
                    cx.update(|cx| {
                        let session = session.upgrade()?;
                        let board =
                            session.read(cx).board_deck().boards().iter().find(|b| {
                                b.id() == id && b.revision() == rev && !b.native_failed()
                            })?;
                        Some(board.snapshot().cloned())
                    })
                else {
                    break;
                };
                if let Some(bytes) = image {
                    let _ = tx.try_send(bytes);
                    break;
                }
            }
        })
        .detach();
    }

    pub(in crate::workspace::library) fn finish_refresh(
        &mut self,
        session: &Entity<AgentSession>,
        id: &str,
        cx: &mut Context<Self>,
    ) {
        let key = (session.entity_id(), id.to_owned());
        let Some((saved, previous)) = self.library.refreshing.remove(&key) else {
            return;
        };
        let Some(board) = session
            .read(cx)
            .board_deck()
            .boards()
            .iter()
            .find(|b| b.id() == id && b.revision() > previous)
        else {
            return;
        };
        let Some((summary, source)) = cx
            .global::<Library>()
            .rows
            .iter()
            .find(|(s, _)| s.id == saved)
            .cloned()
        else {
            return;
        };
        let mut entry = StoredBoard {
            summary,
            source,
            document: board.document().clone(),
        };
        entry.summary.data_at_unix = Some(now_unix_seconds());
        self.save_with_preview(session, board.clone(), entry, cx);
    }
}

fn stored_page(
    root: &Path,
    session: &AgentSession,
    board: &Board,
    key: String,
    title: String,
    shared: bool,
) -> StoredBoard {
    let source = BoardSource {
        project: root.into(),
        agent_id: session.agent_id().as_str().into(),
        session_id: session.cli_id().map(str::to_owned),
        board_id: board.id().to_owned(),
    };
    let doc = board.document().clone();
    let data = doc.data();
    let has_data = match data {
        serde_json::Value::Object(o) => !o.is_empty(),
        serde_json::Value::Null => false,
        _ => true,
    };
    let now = now_unix_seconds();
    let project = root.file_name().unwrap_or_default().to_string_lossy();
    let mut summary = SavedBoardSummary::new(
        key,
        title,
        (!shared).then(|| root.to_owned()),
        project,
        now,
        has_data.then_some(now),
        String::new(),
        None,
    );
    summary.agent_id = Some(source.agent_id.clone());
    summary.agent_name = Some(session.descriptor().name.clone());
    summary.chat_title = Some(session.title().chars().take(256).collect());
    summary.aspect_size = board.reported_size();
    summary.category = if doc.html().contains("<video") {
        BoardCategory::Video
    } else if has_data {
        BoardCategory::Dashboard
    } else if doc.html().contains("<article") {
        BoardCategory::Memo
    } else {
        BoardCategory::Board
    };
    StoredBoard {
        summary,
        source,
        document: doc,
    }
}
