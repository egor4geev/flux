use std::cell::Cell;
use std::path::Path;

use flux_agent::SavedSession;
use gpui::prelude::*;
use gpui::{
    App, Context, DismissEvent, Entity, EventEmitter, FocusHandle, Focusable, ScrollStrategy,
    UniformListScrollHandle, Window,
};

use crate::model::history::{HistoryRow, history_rows, nearest_session, now_seconds};
use crate::services::history::delete_session;
use crate::ui::history::{RESELECT, SessionsPopup, open_ids, resume};
use crate::{self as agents, AgentStore};
use flux_base::agent_registry;
use flux_base::dialog::Dialog;
use flux_base::i18n::{tr, trf};
use flux_base::input::{InputEvent, TextInput};

/// How far Page Up and Page Down go.
const PAGE: usize = 10;

impl EventEmitter<DismissEvent> for SessionsPopup {}

impl Focusable for SessionsPopup {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.filter.focus_handle(cx)
    }
}

impl SessionsPopup {
    /// The sessions of the project are read right away.
    pub fn new(store: Entity<AgentStore>, _: &mut Window, cx: &mut Context<Self>) -> Self {
        let filter = cx.new(|cx| TextInput::new(tr("Filter sessions"), cx));
        let subscription = cx.subscribe(&filter, |this, _, _: &InputEvent, cx| {
            this.selected = 0;
            this.refilter(cx);
            this.scroll.scroll_to_item(0, ScrollStrategy::Top);
        });
        let reselect = RESELECT.with(Cell::take);
        let mut popup = Self {
            open: open_ids(&store, cx),
            sessions: store
                .read(cx)
                .saved_sessions()
                .map(<[SavedSession]>::to_vec),
            store,
            rows: Vec::new(),
            filter,
            selected: 0,
            show_archived: reselect.is_some_and(|(_, archived)| archived),
            scroll: UniformListScrollHandle::new(),
            now: now_seconds(),
            _subscription: subscription,
        };
        popup.refilter(cx);
        popup.read(reselect.map(|(row, _)| row), cx);
        popup
    }

    /// Reads the sessions; the selection then goes to the row asked for.
    pub(in crate::ui::history) fn read(&mut self, select: Option<usize>, cx: &mut Context<Self>) {
        let history = self.store.update(cx, |store, cx| store.history(cx));
        cx.spawn(async move |this, cx| {
            let sessions = history.await;
            this.update(cx, |this, cx| {
                this.sessions = Some(sessions);
                this.selected = select.unwrap_or(this.selected);
                this.refilter(cx);
                if select.is_some() {
                    this.scroll
                        .scroll_to_item(this.selected, ScrollStrategy::Center);
                }
            })
            .ok();
        })
        .detach();
    }

    /// The rows anew; the selection stays where it was, on a session.
    pub(in crate::ui::history) fn refilter(&mut self, cx: &mut Context<Self>) {
        let query = self.filter.read(cx).text();
        let store = self.store.read(cx);
        let sessions = self.sessions.as_deref().unwrap_or_default();
        self.rows = history_rows(sessions, &query, self.now, |session| {
            self.show_archived || !store.is_archived(&session.id)
        });
        self.selected = nearest_session(&self.rows, self.selected, true)
            .or_else(|| nearest_session(&self.rows, self.selected, false))
            .unwrap_or(0);
        cx.notify();
    }

    pub(in crate::ui::history) fn session(&self, row: usize) -> Option<&SavedSession> {
        match self.rows.get(row)? {
            HistoryRow::Heading(_) => None,
            HistoryRow::Session(index) => self.sessions.as_ref()?.get(*index),
        }
    }

    /// The selection moves by `rows`, around the ends when it is one step.
    pub(in crate::ui::history) fn step(&mut self, down: bool, page: bool, cx: &mut Context<Self>) {
        let by = if page { PAGE } else { 1 };
        let last = self.rows.len().saturating_sub(1);
        let next = if down {
            nearest_session(&self.rows, self.selected + by, true)
                .filter(|&row| row != self.selected)
        } else {
            self.selected
                .checked_sub(by)
                .and_then(|row| nearest_session(&self.rows, row, false))
        };
        let end = match (down, page) {
            (true, false) | (false, true) => nearest_session(&self.rows, 0, true),
            (false, false) | (true, true) => nearest_session(&self.rows, last, false),
        };
        if let Some(row) = next.or(end) {
            self.select(row, cx);
        }
    }

    /// The first or the last session.
    pub(in crate::ui::history) fn select_end(&mut self, last: bool, cx: &mut Context<Self>) {
        let from = if last { self.rows.len() } else { 0 };
        if let Some(row) = nearest_session(&self.rows, from, !last) {
            self.select(row, cx);
        }
    }

    fn select(&mut self, row: usize, cx: &mut Context<Self>) {
        self.selected = row;
        // The first session brings its heading along.
        let shown = if row == 1 { 0 } else { row };
        self.scroll.scroll_to_item(shown, ScrollStrategy::Center);
        cx.notify();
    }

    pub(in crate::ui::history) fn open_row(
        &mut self,
        row: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(saved) = self.session(row).cloned() else {
            return;
        };
        resume(&self.store, &saved, window, cx);
        cx.emit(DismissEvent);
    }

    /// To the archive or back.
    pub(in crate::ui::history) fn archive_row(&mut self, row: usize, cx: &mut Context<Self>) {
        let Some(id) = self.session(row).map(|session| session.id.clone()) else {
            return;
        };
        self.store.update(cx, |store, cx| {
            if store.is_archived(&id) {
                store.unarchive(&id, cx)
            } else {
                store.archive(&id, cx)
            }
        });
        self.refilter(cx);
    }

    pub(in crate::ui::history) fn toggle_archived(&mut self, cx: &mut Context<Self>) {
        self.show_archived = !self.show_archived;
        self.refilter(cx);
    }

    /// Deletes a session after a question: its transcript and folder go to the Trash, an open one
    /// is closed first. The popup closes for the question and comes back on the same row.
    pub(in crate::ui::history) fn delete(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(saved) = self.session(index).cloned() else {
            return;
        };
        // The session's own agent deletes it: the history lists every enabled agent's sessions,
        // and the store's factory is the default agent's.
        let Some(factory) = agent_registry::factory(saved.agent_id.as_str(), cx) else {
            return;
        };
        let session = self
            .store
            .read(cx)
            .sessions()
            .iter()
            .find(|session| session.read(cx).session_id() == Some(saved.id.as_str()));
        let session = session.cloned();
        let dialog = match &session {
            Some(_) => Dialog::warning(trf(
                "The session “{0}” is open",
                &[&flux_base::markdown::plain_title(&saved.title)],
            ))
            .message(tr("It closes, and its transcript goes to the Trash."))
            .danger(tr("Close and Delete"))
            .cancel(tr("Cancel")),
            None => Dialog::warning(trf(
                "Delete the session “{0}”?",
                &[&flux_base::markdown::plain_title(&saved.title)],
            ))
            .message(tr("Its transcript goes to the Trash."))
            .danger(tr("Delete"))
            .cancel(tr("Cancel")),
        };
        let show_archived = self.show_archived;
        let answer = dialog.show(window, cx);
        let store = self.store.clone();
        let cwd = store
            .read(cx)
            .root()
            .map(Path::to_path_buf)
            .unwrap_or_default();
        let agent_settings = agent_registry::agent_settings(saved.agent_id.as_str(), cx);
        cx.spawn_in(window, async move |popup, cx| {
            let confirmed = answer.await == Some(0);
            if confirmed {
                if let Some(session) = &session {
                    store
                        .update(cx, |store, cx| store.close_session(session, cx))
                        .ok();
                }
                let id = saved.id.clone();
                let agent_id = saved.agent_id.clone();
                let trashed = cx
                    .background_spawn(async move {
                        delete_session(factory, agent_settings, cwd, agent_id, id)
                    })
                    .await;
                if let Err(error) = trashed {
                    let shown = cx.update(|window, cx| {
                        Dialog::warning(tr("Couldn't delete the session"))
                            .details(error.to_string())
                            .primary(tr("OK"))
                            .show(window, cx)
                    });
                    if let Ok(shown) = shown {
                        shown.await;
                    }
                } else {
                    store
                        .update(cx, |store, cx| {
                            store.forget_session(&saved.id, cx);
                        })
                        .ok();
                }
            }
            // Back to the history, on the row that took the deleted one's place: the popup read
            // again if the question left it open, otherwise opened anew.
            let refreshed = popup.update(cx, |popup, cx| {
                popup.open.remove(&saved.id);
                popup.read(Some(index), cx);
            });
            if refreshed.is_err() {
                RESELECT.with(|reselect| reselect.set(Some((index, show_archived))));
                cx.update(|window, cx| window.dispatch_action(Box::new(agents::ResumeSession), cx))
                    .ok();
            }
        })
        .detach();
    }
}
