use crate::agents::session::AgentSession;
use crate::base::notifications::Notification;
use crate::i18n::tr;
use crate::workspace::{Workspace, library::Library};
use flux_agent::UserInput;
use flux_board::{BoardSource, StandaloneChatTarget as Target, StoredBoard};
use gpui::{Context, Entity, Window};

impl Workspace {
    /// Only clicks on native Flux controls reach this path. Loading a board never starts an agent.
    pub(in crate::workspace::library) fn board_chat(
        &mut self,
        id: &str,
        target: Target,
        request: Option<String>,
        win: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(view) = self
            .library
            .standalone
            .as_ref()
            .map(Entity::entity_id)
            .or_else(|| self.library.gallery.as_ref().map(Entity::entity_id))
        else {
            return;
        };
        let current = self
            .current_claude_chat(win, cx)
            .map(|c| c.read(cx).session().clone());
        let epoch = self.library.epoch;
        let load = Library::read(id.into(), cx);
        cx.spawn_in(win, async move |ws, cx| {
            let board = load.await;
            ws.update_in(cx, |ws, win, cx| {
                if ws.library.epoch != epoch || !ws.library_at(view) {
                    return;
                }
                let Ok(Ok(board)) = board else {
                    ws.library_error(tr("Couldn’t open the board"), cx);
                    return;
                };
                match target {
                    Target::BoardChat => ws.resume_board_chat(board, request, win, cx),
                    Target::NewChat => {
                        let session = ws.claude.update(cx, |store, cx| {
                            store.new_session_for(Some(&board.source.agent_id), None, cx)
                        });
                        if let Some(session) = session {
                            ws.attach_saved(session, board, request, win, cx);
                        } else {
                            ws.library_error(tr("Couldn’t open a chat"), cx);
                        }
                    }
                    Target::CurrentChat => {
                        if let Some(session) = current.filter(|s| ws.claude_chat(s, cx).is_some()) {
                            ws.attach_saved(session, board, request, win, cx);
                        } else {
                            ws.library_error(tr("Open a chat to attach this board"), cx);
                        }
                    }
                }
            })
            .ok();
        })
        .detach();
    }

    fn library_at(&self, id: gpui::EntityId) -> bool {
        self.library
            .standalone
            .as_ref()
            .map(Entity::entity_id)
            .or_else(|| self.library.gallery.as_ref().map(Entity::entity_id))
            == Some(id)
    }

    fn library_error(&mut self, message: &'static str, cx: &mut Context<Self>) {
        if let Some(view) = &self.library.standalone {
            view.update(cx, |v, cx| {
                if let Some(id) = v.current_id().map(String::from) {
                    v.mark_refresh_failed(&id, message.into(), cx);
                }
            });
        }
        self.notify(Notification::error(message), cx);
    }

    fn resume_board_chat(
        &mut self,
        board: StoredBoard,
        request: Option<String>,
        win: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let source = &board.source;
        let unavailable = tr("The original chat is unavailable in this project");
        if Some(source.project.as_path()) != self.root() || source.session_id.is_none() {
            self.library_error(unavailable, cx);
            return;
        }
        let existing = self
            .claude
            .read(cx)
            .sessions()
            .iter()
            .find(|s| matches_source(s.read(cx), source))
            .cloned();
        if let Some(session) = existing {
            self.attach_saved(session, board, request, win, cx);
            return;
        }
        // Never reconstruct a deleted chat from the gallery's old session ID.
        let history = self.claude.update(cx, |store, cx| store.history(cx));
        let epoch = self.library.epoch;
        cx.spawn_in(win, async move |ws, cx| {
            let found = history.await.into_iter().find(|s| {
                s.agent_id.as_str() == board.source.agent_id
                    && Some(&s.id) == board.source.session_id.as_ref()
            });
            ws.update_in(cx, |ws, win, cx| {
                if !ws.library.open() || ws.library.epoch != epoch {
                    return;
                }
                let session = found
                    .and_then(|saved| ws.claude.update(cx, |store, cx| store.resume(&saved, cx)));
                if let Some(session) = session.filter(|s| matches_source(s.read(cx), &board.source))
                {
                    ws.attach_saved(session, board, request, win, cx);
                } else {
                    ws.library_error(unavailable, cx);
                }
            })
            .ok();
        })
        .detach();
    }

    fn attach_saved(
        &mut self,
        session: Entity<AgentSession>,
        board: StoredBoard,
        request: Option<String>,
        win: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if session.read(cx).is_flow() || session.read(cx).is_subagent() {
            self.library_error(tr("Open a chat to attach this board"), cx);
            return;
        }
        self.close_library(win, cx);
        self.open_claude_session(&session, win, cx);
        let ready = session.update(cx, |s, cx| s.when_loaded(cx));
        cx.spawn_in(win, async move |ws, cx| {
            if ready.await.is_err() {
                return;
            }
            ws.update_in(cx, |ws, win, cx| {
                ws.install_saved(session, board, request, win, cx)
            })
            .ok();
        })
        .detach();
    }

    fn install_saved(
        &mut self,
        session: Entity<AgentSession>,
        board: StoredBoard,
        request: Option<String>,
        win: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(chat) = self.claude_chat(&session, cx) else {
            return;
        };
        let owner = session.entity_id();
        let same = Some(board.source.project.as_path()) == self.root()
            && matches_source(session.read(cx), &board.source);
        let id = if same {
            board.source.board_id
        } else {
            format!("saved-{}", board.summary.id)
        };
        let wide = chat.read(cx).board_is_wide();
        let result = session.update(cx, |s, cx| {
            let old = s
                .board_deck()
                .boards()
                .iter()
                .find(|b| b.id() == id)
                .map(|b| b.revision());
            let revision = match old {
                Some(rev) => rev,
                None => s
                    .show_board(
                        id.clone(),
                        board.summary.title,
                        board.document,
                        true,
                        wide,
                        cx,
                    )
                    .ok()?,
            };
            s.select_board(&id, cx);
            if !s.board_deck().is_open() {
                s.toggle_board(wide, cx);
            }
            Some(revision)
        });
        let Some(rev) = result else {
            self.library_error(tr("Couldn’t open the board"), cx);
            return;
        };
        self.library
            .links
            .insert((owner, id.clone()), board.summary.id.clone());
        self.sync_bookmark(&chat, cx);
        if let Some(prompt) = request {
            if prompt.is_empty() {
                if session.read(cx).model().is_working() {
                    self.library_error(tr("Wait for the current agent response"), cx);
                    return;
                }
                let key = serde_json::to_string(&id).unwrap_or_default();
                let text = trf_refresh(&key);
                self.library
                    .refreshing
                    .insert((owner, id), (board.summary.id, rev));
                session.update(cx, |s, cx| {
                    s.send(
                        UserInput {
                            text,
                            images: Vec::new(),
                            priority: None,
                        },
                        cx,
                    )
                });
            } else {
                chat.update(cx, |v, cx| v.insert(&prompt, win, cx));
            }
        }
    }

    pub(in crate::workspace) fn finish_board_updates(
        &mut self,
        session: &Entity<AgentSession>,
        failed: bool,
        cx: &mut Context<Self>,
    ) {
        let owner = session.entity_id();
        let keys: Vec<_> = self
            .library
            .refreshing
            .keys()
            .filter(|(who, _)| *who == owner)
            .cloned()
            .collect();
        for key in keys {
            if failed {
                self.library.refreshing.remove(&key);
            } else {
                self.finish_refresh(session, &key.1, cx);
            }
        }
    }
}

fn matches_source(session: &AgentSession, source: &BoardSource) -> bool {
    session.agent_id().as_str() == source.agent_id
        && session.cli_id().is_some()
        && session.cli_id() == source.session_id.as_deref()
}

fn trf_refresh(key: &str) -> String {
    crate::i18n::trf(
        "Refresh the data for board {0} using update_board with this ID. Keep its layout.",
        &[&key],
    )
}
