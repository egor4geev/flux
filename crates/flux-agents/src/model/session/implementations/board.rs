use std::sync::Arc;

use flux_board::{
    BoardPoint, BoardQuestion, Deck, Document, Event, Placement, PlacementPreference, StretchTarget,
};
use gpui::Context;
use serde_json::Value;

use crate::api::SessionEvent;
use crate::model::session::AgentSession;

impl AgentSession {
    pub fn board_deck(&self) -> &Deck {
        &self.board
    }

    /// MCP `show_board`: adds or replaces a board page on this chat session. Returns the new
    /// board revision. Respects `Placement::Hidden` and manual tab selection.
    pub fn show_board(
        &mut self,
        id: String,
        title: String,
        document: Document,
        attention: bool,
        wide: bool,
        cx: &mut Context<Self>,
    ) -> Result<u64, &'static str> {
        let lookup = id.clone();
        self.board.show(id, title, document, attention, wide)?;
        let rev = self
            .board
            .boards()
            .iter()
            .find(|b| b.id() == lookup)
            .map_or(0, |b| b.revision());
        cx.emit(SessionEvent::Changed);
        cx.notify();
        Ok(rev)
    }

    /// MCP `update_board`: updates page data in place without forcing a hidden board open.
    pub fn update_board(
        &mut self,
        id: &str,
        data: Value,
        cx: &mut Context<Self>,
    ) -> Result<u64, &'static str> {
        self.board.update(id, data)?;
        let rev = self
            .board
            .boards()
            .iter()
            .find(|b| b.id() == id)
            .map_or(0, |b| b.revision());
        cx.emit(SessionEvent::Changed);
        cx.notify();
        Ok(rev)
    }

    /// MCP `point_on_board`: points to `selector` on `board_id` (or the active board).
    pub fn point_on_board(
        &mut self,
        board_id: Option<&str>,
        selector: String,
        wide: bool,
        cx: &mut Context<Self>,
    ) -> Result<BoardPoint, &'static str> {
        let point = self.board.point(board_id, selector, wide)?;
        cx.emit(SessionEvent::Changed);
        cx.notify();
        Ok(point)
    }

    /// Consumes a queued pointer request once delivered to the native page host.
    pub fn take_board_point(&mut self) -> Option<BoardPoint> {
        self.board.take_pending_point()
    }

    /// MCP `ask_on_board`: registers a question mirrored in the chat's progress strip.
    pub fn ask_on_board(
        &mut self,
        id: String,
        question: String,
        choices: Vec<String>,
        board_id: Option<String>,
        cx: &mut Context<Self>,
    ) -> Result<BoardQuestion, &'static str> {
        let asked = self.board.ask(id, question, choices, board_id)?;
        cx.emit(SessionEvent::Changed);
        cx.notify();
        Ok(asked)
    }

    /// Resolves an active board question once answered from either the page or the progress strip.
    pub fn resolve_board_question(&mut self, id: &str, cx: &mut Context<Self>) -> bool {
        if !self.board.resolve_question(id) {
            return false;
        }
        cx.emit(SessionEvent::Changed);
        cx.notify();
        true
    }

    /// Stores a captured PNG snapshot for `(id, revision)`. Stale revisions are ignored.
    pub fn set_board_snapshot(
        &mut self,
        id: &str,
        revision: u64,
        png: Arc<[u8]>,
        cx: &mut Context<Self>,
    ) -> bool {
        if !self.board.set_snapshot(id, revision, png) {
            return false;
        }
        cx.emit(SessionEvent::Changed);
        cx.notify();
        true
    }

    /// Marks whether the native page has painted its first frame (`Event::Ready`).
    pub fn set_board_ready(
        &mut self,
        id: &str,
        revision: u64,
        ready: bool,
        cx: &mut Context<Self>,
    ) -> bool {
        if !self.board.set_ready(id, revision, ready) {
            return false;
        }
        cx.emit(SessionEvent::Changed);
        cx.notify();
        true
    }

    /// Mark a native failure independently from arbitrary diagnostics in the document.
    pub fn fail_board_page(&mut self, id: &str, revision: u64, cx: &mut Context<Self>) {
        if self.board.fail_native_page(id, revision) {
            cx.emit(SessionEvent::Changed);
            cx.notify();
        }
    }

    /// Applies a non-interactive page event.
    pub fn apply_board_event(
        &mut self,
        board_id: &str,
        revision: u64,
        event: Event,
        cx: &mut Context<Self>,
    ) {
        if self.board.apply_event(board_id, revision, event) {
            cx.emit(SessionEvent::Changed);
            cx.notify();
        }
    }

    pub fn select_board(&mut self, id: &str, cx: &mut Context<Self>) -> bool {
        if !self.board.select(id) {
            return false;
        }
        cx.emit(SessionEvent::Changed);
        cx.notify();
        true
    }

    pub fn set_board_placement(&mut self, placement: Placement, cx: &mut Context<Self>) {
        self.board.place(placement);
        cx.emit(SessionEvent::Changed);
        cx.notify();
    }

    pub fn set_board_preference(
        &mut self,
        preference: PlacementPreference,
        wide: bool,
        cx: &mut Context<Self>,
    ) {
        self.board.set_preference(preference, wide);
        cx.emit(SessionEvent::Changed);
        cx.notify();
    }

    pub fn set_board_auto_open(&mut self, enabled: bool, cx: &mut Context<Self>) {
        self.board.set_auto_open(enabled);
        cx.emit(SessionEvent::Changed);
        cx.notify();
    }

    pub fn toggle_board(&mut self, wide: bool, cx: &mut Context<Self>) -> Placement {
        let next = self.board.toggle(wide);
        cx.emit(SessionEvent::Changed);
        cx.notify();
        next
    }

    pub fn collapse_board(&mut self, cx: &mut Context<Self>) -> Placement {
        let next = self.board.collapse();
        cx.emit(SessionEvent::Changed);
        cx.notify();
        next
    }

    pub fn tuck_board(&mut self, cx: &mut Context<Self>) -> Placement {
        let next = self.board.tuck();
        cx.emit(SessionEvent::Changed);
        cx.notify();
        next
    }

    pub fn dismiss_board(&mut self, cx: &mut Context<Self>) -> Placement {
        let next = self.board.dismiss();
        cx.emit(SessionEvent::Changed);
        cx.notify();
        next
    }

    pub fn toggle_full_board(&mut self, wide: bool, cx: &mut Context<Self>) -> Placement {
        let next = self.board.toggle_full(wide);
        cx.emit(SessionEvent::Changed);
        cx.notify();
        next
    }

    pub fn drop_board(&mut self, id: &str, cx: &mut Context<Self>) -> bool {
        if !self.board.remove(id) {
            return false;
        }
        cx.emit(SessionEvent::Changed);
        cx.notify();
        true
    }

    pub fn set_board_split(&mut self, vertical: bool, fraction: f32, cx: &mut Context<Self>) {
        if vertical {
            self.board.set_top_fraction(fraction);
        } else {
            self.board.set_side_fraction(fraction);
        }
        cx.emit(SessionEvent::Changed);
        cx.notify();
    }

    pub fn commit_board_stretch(&mut self, target: StretchTarget, cx: &mut Context<Self>) {
        self.board.commit_stretch(target);
        cx.emit(SessionEvent::Changed);
        cx.notify();
    }

    pub fn adapt_board_to_width(&mut self, wide: bool, cx: &mut Context<Self>) -> bool {
        if !self.board.adapt_to_width(wide) {
            return false;
        }
        cx.emit(SessionEvent::Changed);
        cx.notify();
        true
    }

    #[cfg(feature = "scenario")]
    pub fn reset_board_deck(&mut self, cx: &mut Context<Self>) {
        self.board = Deck::default();
        cx.emit(SessionEvent::Changed);
        cx.notify();
    }
}
