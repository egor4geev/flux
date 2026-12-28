//! Board header interactions. The gallery host owns the result of a save.

use flux_board::{Board, BoardHostEvent};
use gpui::{App, Context, Window};

use crate::ui::chat::AgentChat;

impl AgentChat {
    /// Reflect a confirmed gallery title and scope, or clear the bookmark on deletion.
    pub fn set_board_saved(
        &mut self,
        board_id: &str,
        saved: Option<(String, bool)>,
        cx: &mut Context<Self>,
    ) {
        if self.board.set_saved(board_id, saved) {
            cx.notify();
        }
    }

    pub(super) fn visible_board<'a>(&self, cx: &'a App) -> Option<&'a Board> {
        let deck = self.session.read(cx).board_deck();
        if self.agents.is_empty() && deck.is_open() {
            deck.current()
        } else {
            None
        }
    }

    pub(super) fn begin_board_save(
        &mut self,
        id: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(board) = self.visible_board(cx).filter(|b| b.id() == id) else {
            return;
        };
        let title = board.title().to_owned();
        if window.focused(cx).is_none() {
            self.focus_composer(window, cx);
        }
        self.request_current_snapshot(window, cx);
        self.board.begin_save(id, &title, window, cx);
    }

    /// Check again at commit time. A session can change the active board between frames.
    pub(super) fn confirm_board_save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let title = self
            .visible_board(cx)
            .filter(|b| Some(b.id()) == self.board.save_board_id())
            .map(|b| b.title().to_owned());
        self.board.finish_save(title.as_deref(), window, cx);
    }

    pub(super) fn sync_save_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(editing) = self.board.save_board_id()
            && self.visible_board(cx).map(Board::id) != Some(editing)
        {
            self.board.finish_save(None, window, cx);
        }
    }

    pub(super) fn remove_board_tab(
        &mut self,
        id: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.board.close_menu();
        if self
            .session
            .update(cx, |session, cx| session.drop_board(&id, cx))
        {
            self.on_board_removed_annotations(&id, cx);
            self.board.set_saved(&id, None);
            self.board
                .emit_host_event(BoardHostEvent::BoardRemoved { board_id: id }, window, cx);
        }
    }
}
