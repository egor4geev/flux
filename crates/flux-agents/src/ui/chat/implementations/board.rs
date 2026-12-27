use std::rc::Rc;
use std::sync::Arc;

use flux_board::actions::{
    AnnotateBoard, DismissBoard, PlaceSide, PlaceThumbnail, PlaceTop, ToggleBoard, ToggleFullBoard,
};
use flux_board::{
    BoardCommand, BoardHostCallback, BoardHostEvent, BoardPoint, BoardQuestion, Document, Event,
    Placement, PlacementPreference, SurfaceGeometry, WIDE_CHAT_THRESHOLD,
};
use gpui::prelude::*;
use gpui::{App, Context, Div, MouseButton, MouseMoveEvent, MouseUpEvent, Window, point, px};
use serde_json::Value;

use crate::model::progress::{ProgressOption, ProgressQuestion};
use crate::ui::chat::AgentChat;
use flux_base::context_menu::Cancel;

impl AgentChat {
    /// Subscribes the workspace native-page host to geometry, placement, snapshot, and point events.
    pub fn set_board_host_callback(&mut self, callback: Option<BoardHostCallback>) {
        self.board.set_host_callback(callback);
    }

    /// Tells the board view that a workspace-level overlay (file finder, palette, modal, menu,
    /// tab drag) overlaps the window, forcing snapshot fallback and `live_wanted = false`.
    pub fn set_board_occluded(&mut self, occluded: bool, cx: &mut Context<Self>) {
        if self.board.set_host_occluded(occluded) {
            cx.notify();
        }
    }

    /// Enables the transparent stage cutout when a real native webview is mounted underneath Flux.
    pub fn set_board_native_cutout(&mut self, enabled: bool, cx: &mut Context<Self>) {
        if self.board.set_native_cutout(enabled) {
            cx.notify();
        }
    }

    /// Latest measured stage geometry in window logical pixels.
    pub fn board_surface_geometry(&self) -> Option<SurfaceGeometry> {
        self.board.last_surface().cloned()
    }

    /// True when a chat-local or board-local overlay (board menu, drag gesture, composer menu or
    /// `@`/`/` suggestions list) overlaps the board stage.
    pub fn has_board_overlay(&self, cx: &App) -> bool {
        self.board.has_local_occlusion() || self.composer_has_overlay(cx)
    }

    fn composer_has_overlay(&self, cx: &App) -> bool {
        self.composer.read(cx).has_open_overlay()
            || self
                .agent_composer
                .as_ref()
                .is_some_and(|composer| composer.read(cx).has_open_overlay())
    }

    pub fn show_board(
        &mut self,
        id: String,
        title: String,
        document: Document,
        attention: bool,
        cx: &mut Context<Self>,
    ) -> Result<u64, &'static str> {
        let wide = self.board_is_wide();
        self.session.update(cx, |session, cx| {
            session.show_board(id, title, document, attention, wide, cx)
        })
    }

    pub fn update_board(
        &mut self,
        id: &str,
        data: Value,
        cx: &mut Context<Self>,
    ) -> Result<u64, &'static str> {
        self.session
            .update(cx, |session, cx| session.update_board(id, data, cx))
    }

    pub fn point_on_board(
        &mut self,
        board_id: Option<&str>,
        selector: String,
        cx: &mut Context<Self>,
    ) -> Result<BoardPoint, &'static str> {
        let wide = self.board_is_wide();
        self.session.update(cx, |session, cx| {
            session.point_on_board(board_id, selector, wide, cx)
        })
    }

    pub fn ask_on_board(
        &mut self,
        id: String,
        question: String,
        choices: Vec<String>,
        board_id: Option<String>,
        cx: &mut Context<Self>,
    ) -> Result<BoardQuestion, &'static str> {
        self.session.update(cx, |session, cx| {
            session.ask_on_board(id, question, choices, board_id, cx)
        })
    }

    pub fn set_board_snapshot(
        &mut self,
        id: &str,
        revision: u64,
        png: Arc<[u8]>,
        cx: &mut Context<Self>,
    ) -> bool {
        self.session.update(cx, |session, cx| {
            session.set_board_snapshot(id, revision, png, cx)
        })
    }

    pub fn set_board_ready(
        &mut self,
        id: &str,
        revision: u64,
        ready: bool,
        cx: &mut Context<Self>,
    ) -> bool {
        self.session.update(cx, |session, cx| {
            session.set_board_ready(id, revision, ready, cx)
        })
    }

    pub fn handle_board_event(
        &mut self,
        board_id: &str,
        revision: u64,
        event: Event,
        cx: &mut Context<Self>,
    ) {
        self.session.update(cx, |session, cx| {
            session.apply_board_event(board_id, revision, event, cx)
        });
    }

    pub fn board_is_wide(&self) -> bool {
        self.board.chat_size().0 >= WIDE_CHAT_THRESHOLD
    }

    /// Finishes `AgentChat::new` initialization: wires board strip callbacks and starts the ticker.
    pub(in crate::ui::chat) fn init_board_chat(&mut self, cx: &mut Context<Self>) {
        self.wire_board_progress_callbacks(cx);
        let weak_resize = cx.weak_entity();
        self.board
            .set_stage_resize_callback(Some(Rc::new(move |cx| {
                weak_resize.update(cx, |_, cx| cx.notify()).ok();
            })));
        let composer = self.composer.clone();
        self._subscriptions
            .push(cx.observe(&composer, |chat, composer, cx| {
                let overlay = composer.read(cx).has_open_overlay();
                if chat.board.set_composer_occluded(overlay) {
                    cx.notify();
                }
            }));
        self.update_ticker(cx);
    }

    /// Connects progress strip board callbacks ("Show on board", "Back to chat", custom answers)
    /// when `AgentChat` is constructed.
    fn wire_board_progress_callbacks(&mut self, cx: &Context<Self>) {
        let weak_show = cx.weak_entity();
        let on_show = Rc::new(move |window: &mut Window, cx: &mut App| {
            weak_show
                .update(cx, |chat, cx| {
                    chat.apply_board_command(BoardCommand::Open, window, cx);
                })
                .ok();
        });
        let weak_back = cx.weak_entity();
        let on_return = Rc::new(move |window: &mut Window, cx: &mut App| {
            weak_back
                .update(cx, |chat, cx| {
                    chat.apply_board_command(BoardCommand::ToggleFull, window, cx);
                })
                .ok();
        });
        let weak_answer = cx.weak_entity();
        let on_answer = Rc::new(
            move |question_id: String, choice: usize, window: &mut Window, cx: &mut App| {
                weak_answer
                    .update(cx, |chat, cx| {
                        // The host completes the reply before clearing the question. Clearing
                        // it here would cancel the pending tool before its deferred event runs.
                        chat.board.emit_host_event(
                            BoardHostEvent::QuestionAnswered {
                                id: question_id.clone(),
                                choice,
                            },
                            window,
                            cx,
                        );
                        cx.notify();
                    })
                    .ok();
            },
        );
        self.progress
            .set_board_callbacks(Some(on_show), Some(on_return));
        self.progress.set_answer_callback(Some(on_answer));
    }

    /// Synchronizes decoded snapshot, progress strip, board question, composer recall button, and
    /// host surface events before each render.
    pub(in crate::ui::chat) fn sync_board_state(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.board
            .set_composer_occluded(self.composer_has_overlay(cx));
        self.adapt_auto_placement(cx);
        self.sync_save_form(window, cx);
        self.sync_annotation_target(window, cx);
        let (snapshot_entry, deck_has_boards, deck_placement, deck_has_news, board_question) = {
            let session = self.session.read(cx);
            let deck = session.board_deck();
            self.progress.sync_deck(deck);
            let snapshot_entry = deck.current().and_then(|board| {
                Some((
                    board.id().to_string(),
                    board.revision(),
                    board.snapshot()?.clone(),
                ))
            });
            (
                snapshot_entry,
                deck.has_boards(),
                deck.placement(),
                deck.has_news(),
                deck.pending_question().cloned(),
            )
        };
        self.board.sync_snapshot_entry(snapshot_entry, cx);
        self.sync_board_question_and_recall(
            deck_has_boards,
            deck_placement,
            deck_has_news,
            board_question,
            cx,
        );
        self.flush_board_host_updates(window, cx);
    }

    fn adapt_auto_placement(&self, cx: &mut Context<Self>) {
        let wide = self.board_is_wide();
        let deck = self.session.read(cx).board_deck();
        if deck.preference() != PlacementPreference::Auto {
            return;
        }
        let placement = deck.placement();
        let mismatch =
            (placement == Placement::Side && !wide) || (placement == Placement::Top && wide);
        if mismatch {
            let session = self.session.clone();
            cx.defer(move |cx| {
                session.update(cx, |s, cx| {
                    s.adapt_board_to_width(wide, cx);
                });
            });
        }
    }

    fn sync_board_question_and_recall(
        &mut self,
        has_boards: bool,
        placement: Placement,
        has_news: bool,
        board_question: Option<BoardQuestion>,
        cx: &mut Context<Self>,
    ) {
        let strip_q = board_question.map(|q| ProgressQuestion {
            id: q.id,
            text: q.question,
            options: q
                .choices
                .into_iter()
                .map(|label| ProgressOption {
                    label,
                    description: None,
                    recommended: false,
                })
                .collect(),
            allows_custom_answer: false,
            from_session: false,
        });
        let current_strip_q = self
            .progress
            .model
            .override_data
            .as_ref()
            .and_then(|d| d.question.as_ref());
        if current_strip_q != strip_q.as_ref() {
            self.progress.set_question(strip_q);
        }
        // An empty interactive chat starts as Thumbnail but has no thumbnail to click.
        let allows_board = {
            let s = self.session.read(cx);
            !s.is_subagent() && !s.is_flow()
        };
        let recall = board_recall_state(has_boards, placement, has_news, allows_board);
        let weak = cx.weak_entity();
        let on_show: Option<crate::ui::composer::ShowBoardCallback> = recall.map(|_| {
            Rc::new(move |window: &mut Window, cx: &mut App| {
                weak.update(cx, |chat, cx| {
                    chat.apply_board_command(BoardCommand::Open, window, cx);
                })
                .ok();
            }) as crate::ui::composer::ShowBoardCallback
        });
        self.composer
            .update(cx, |composer, _| composer.set_board_recall(recall, on_show));
    }

    fn flush_board_host_updates(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(point) = self
            .session
            .update(cx, |session, _| session.take_board_point())
        {
            self.board
                .emit_host_event(BoardHostEvent::PointRequested(point), window, cx);
        }
        let weak_geo = cx.weak_entity();
        let window_handle = window.window_handle();
        cx.defer(move |cx| {
            let _ = window_handle.update(cx, |_, window, cx| {
                weak_geo
                    .update(cx, |chat, cx| {
                        let next = chat
                            .board
                            .compute_surface_geometry(chat.session.read(cx).board_deck());
                        chat.board.emit_surface_if_changed(next, window, cx);
                    })
                    .ok();
            });
        });
    }

    /// Attaches board keyboard actions and gesture mouse handlers to the chat root element.
    pub(in crate::ui::chat) fn with_board_handlers(
        &self,
        root: Div,
        cx: &mut Context<Self>,
    ) -> Div {
        let root = root
            .on_action(cx.listener(|this, _: &ToggleBoard, window, cx| {
                this.toggle_board_action(window, cx);
            }))
            .on_action(cx.listener(|this, _: &DismissBoard, window, cx| {
                this.apply_board_command(BoardCommand::Dismiss, window, cx);
            }))
            .on_action(cx.listener(|this, _: &ToggleFullBoard, window, cx| {
                this.apply_board_command(BoardCommand::ToggleFull, window, cx);
            }))
            .on_action(cx.listener(|this, _: &PlaceSide, window, cx| {
                this.apply_board_command(
                    BoardCommand::SetPreference(PlacementPreference::Side),
                    window,
                    cx,
                );
            }))
            .on_action(cx.listener(|this, _: &PlaceTop, window, cx| {
                this.apply_board_command(
                    BoardCommand::SetPreference(PlacementPreference::Top),
                    window,
                    cx,
                );
            }))
            .on_action(cx.listener(|this, _: &PlaceThumbnail, window, cx| {
                this.apply_board_command(BoardCommand::Tuck, window, cx);
            }))
            .on_action(cx.listener(|this, _: &AnnotateBoard, window, cx| {
                this.apply_board_command(BoardCommand::ToggleAnnotate, window, cx);
            }))
            .capture_key_down(cx.listener(|this, event: &gpui::KeyDownEvent, window, cx| {
                if event.keystroke.key == "escape" && !event.keystroke.modifiers.modified() {
                    if this.board.close_menu() {
                        cx.stop_propagation();
                        this.focus_composer(window, cx);
                        cx.notify();
                    } else if this.handle_annotation_escape(window, cx) {
                        cx.stop_propagation();
                    }
                }
            }))
            .on_action(cx.listener(|this, _: &Cancel, window, cx| {
                if this.board.close_menu() {
                    this.focus_composer(window, cx);
                    cx.notify();
                } else if !this.handle_annotation_escape(window, cx) {
                    cx.propagate();
                }
            }))
            .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, _, cx| {
                this.on_board_mouse_move(event, cx);
            }))
            .capture_any_mouse_up(cx.listener(|this, event: &MouseUpEvent, window, cx| {
                if event.button == MouseButton::Left {
                    this.on_board_mouse_up(window, cx);
                }
            }))
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|this, _: &MouseUpEvent, window, cx| {
                    this.on_board_mouse_up(window, cx);
                }),
            );
        #[cfg(feature = "scenario")]
        let root = super::board_scenario::board_scenario_actions(root, cx);
        root
    }

    fn toggle_board_action(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let wide = self.board_is_wide();
        let was_open = self.session.read(cx).board_deck().is_open();
        if was_open {
            self.cancel_board_annotation(cx);
            self.request_current_snapshot(window, cx);
        }
        let next = self
            .session
            .update(cx, |session, cx| session.toggle_board(wide, cx));
        self.board.close_menu();
        self.emit_placement(next, window, cx);
        if !matches!(next, Placement::Side | Placement::Top | Placement::Full) {
            self.focus_composer(window, cx);
        }
        cx.notify();
    }

    pub(super) fn request_current_snapshot(&self, window: &mut Window, cx: &mut Context<Self>) {
        let current = self
            .session
            .read(cx)
            .board_deck()
            .current()
            .map(|b| (b.id().to_string(), b.revision()));
        if let Some((id, rev)) = current {
            self.board.request_snapshot_for(id, rev, window, cx);
        }
    }

    pub(in crate::ui::chat) fn apply_board_command(
        &mut self,
        cmd: BoardCommand,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.handle_annotation_command(&cmd, window, cx) {
            cx.notify();
            return;
        }
        match cmd {
            BoardCommand::Select(id) => self.cmd_select_board(id, window, cx),
            BoardCommand::Place(_)
            | BoardCommand::SetPreference(_)
            | BoardCommand::ToggleFull
            | BoardCommand::Collapse
            | BoardCommand::Tuck
            | BoardCommand::Dismiss
            | BoardCommand::Open => self.apply_placement_command(cmd, window, cx),
            BoardCommand::ToggleAutoOpen => {
                let next = !self.session.read(cx).board_deck().auto_open();
                self.session
                    .update(cx, |session, cx| session.set_board_auto_open(next, cx));
            }
            BoardCommand::Remove(id) => self.remove_board_tab(id, window, cx),
            BoardCommand::BeginSave(id) => self.begin_board_save(id, window, cx),
            BoardCommand::SetSaveScope(shared) => self.board.set_save_scope(shared, window, cx),
            BoardCommand::ConfirmSave => self.confirm_board_save(window, cx),
            BoardCommand::CancelSave => self.board.finish_save(None, window, cx),
            BoardCommand::ToggleMenu => {
                if !self.board.is_menu_open() {
                    self.request_current_snapshot(window, cx);
                }
                self.board.toggle_menu(None);
            }
            BoardCommand::CloseMenu => {
                self.board.close_menu();
            }
            BoardCommand::OpenMenuAt { x, y } => {
                self.board.open_menu(Some(point(px(x), px(y))));
            }
            BoardCommand::StartSplit { vertical } => {
                self.request_current_snapshot(window, cx);
                self.board.begin_split(vertical);
            }
            BoardCommand::StartStretch { start_x, start_y } => {
                let session = self.session.read(cx);
                self.board
                    .begin_stretch(start_x, start_y, session.board_deck());
            }
            BoardCommand::StartFling { start_x } => {
                self.board.begin_fling(start_x);
            }
            BoardCommand::CommitStretch(target) => {
                self.session
                    .update(cx, |session, cx| session.commit_board_stretch(target, cx));
                self.emit_placement(target.placement, window, cx);
            }
            _ => {}
        }
        cx.notify();
    }

    fn cmd_select_board(&mut self, id: String, window: &mut Window, cx: &mut Context<Self>) {
        self.board.close_menu();
        self.cancel_board_annotation(cx);
        self.request_current_snapshot(window, cx);
        if self
            .session
            .update(cx, |session, cx| session.select_board(&id, cx))
        {
            let rev = self
                .session
                .read(cx)
                .board_deck()
                .current()
                .map_or(0, |b| b.revision());
            self.board.emit_host_event(
                BoardHostEvent::ActiveBoardChanged {
                    board_id: Some(id),
                    revision: rev,
                },
                window,
                cx,
            );
        }
    }

    fn apply_placement_command(
        &mut self,
        cmd: BoardCommand,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let wide = self.board_is_wide();
        if !matches!(cmd, BoardCommand::Open) {
            self.board.cancel_gestures();
        }
        match cmd {
            BoardCommand::Place(placement) => {
                self.board.close_menu();
                if matches!(placement, Placement::Thumbnail | Placement::Hidden) {
                    self.cancel_board_annotation(cx);
                    self.request_current_snapshot(window, cx);
                }
                self.session
                    .update(cx, |session, cx| session.set_board_placement(placement, cx));
                self.emit_placement(placement, window, cx);
                if matches!(placement, Placement::Thumbnail | Placement::Hidden) {
                    self.focus_composer(window, cx);
                }
            }
            BoardCommand::SetPreference(pref) => {
                self.board.close_menu();
                self.session.update(cx, |session, cx| {
                    session.set_board_preference(pref, wide, cx)
                });
                let next = self.session.read(cx).board_deck().placement();
                self.emit_placement(next, window, cx);
            }
            BoardCommand::ToggleFull => {
                self.board.close_menu();
                let next = self
                    .session
                    .update(cx, |session, cx| session.toggle_full_board(wide, cx));
                self.emit_placement(next, window, cx);
            }
            BoardCommand::Collapse => {
                self.board.close_menu();
                self.cancel_board_annotation(cx);
                self.request_current_snapshot(window, cx);
                let next = self
                    .session
                    .update(cx, |session, cx| session.collapse_board(cx));
                self.emit_placement(next, window, cx);
                self.focus_composer(window, cx);
            }
            BoardCommand::Tuck => {
                self.board.close_menu();
                self.cancel_board_annotation(cx);
                self.request_current_snapshot(window, cx);
                let next = self
                    .session
                    .update(cx, |session, cx| session.tuck_board(cx));
                self.emit_placement(next, window, cx);
                self.focus_composer(window, cx);
            }
            BoardCommand::Dismiss => {
                self.board.close_menu();
                self.cancel_board_annotation(cx);
                self.request_current_snapshot(window, cx);
                let next = self
                    .session
                    .update(cx, |session, cx| session.dismiss_board(cx));
                self.emit_placement(next, window, cx);
                self.focus_composer(window, cx);
            }
            BoardCommand::Open => {
                if self.board.take_suppress_cover_click() {
                    return;
                }
                self.board.close_menu();
                let next = self.session.read(cx).board_deck().open_placement(wide);
                self.session
                    .update(cx, |session, cx| session.set_board_placement(next, cx));
                self.emit_placement(next, window, cx);
            }
            _ => {}
        }
    }

    fn emit_placement(&self, placement: Placement, window: &mut Window, cx: &mut Context<Self>) {
        let board_id = self
            .session
            .read(cx)
            .board_deck()
            .current()
            .map(|b| b.id().to_string());
        self.board.emit_host_event(
            BoardHostEvent::PlacementChanged {
                placement,
                board_id,
            },
            window,
            cx,
        );
    }

    fn on_board_mouse_move(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
        if !self.board.has_active_gesture() {
            return;
        }
        if let Some((vertical, fraction)) = self.board.update_split(event.position) {
            self.session.update(cx, |session, cx| {
                session.set_board_split(vertical, fraction, cx)
            });
            cx.notify();
            return;
        }
        let updated_stretch = {
            let session = self.session.read(cx);
            self.board
                .update_stretch(event.position, session.board_deck())
        };
        if updated_stretch {
            cx.notify();
            return;
        }
        if self.board.update_fling(f32::from(event.position.x)) {
            cx.notify();
        }
    }

    fn on_board_mouse_up(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.board.end_split() {
            self.session.read(cx).persist_board(cx);
            cx.notify();
            return;
        }
        if let Some(target) = self.board.end_stretch() {
            self.apply_board_command(BoardCommand::CommitStretch(target), window, cx);
            return;
        }
        if let Some(dismiss) = self.board.end_fling() {
            if dismiss {
                self.apply_board_command(BoardCommand::Dismiss, window, cx);
            } else {
                cx.notify();
            }
        }
    }
}

/// Decides whether the composer footer's "Board" button is shown and whether it carries a news dot.
fn board_recall_state(
    has_boards: bool,
    placement: Placement,
    has_news: bool,
    allows_board: bool,
) -> Option<bool> {
    let empty = !has_boards && placement == Placement::Thumbnail;
    (allows_board && (empty || placement == Placement::Hidden)).then_some(has_news)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_chat_shows_board_button_and_respects_open_hidden_and_chat_kind() {
        // Empty interactive chat shows the visible "Board" button with no news dot.
        assert_eq!(
            board_recall_state(false, Placement::Thumbnail, false, true),
            Some(false)
        );
        // Opening the empty board hides the recall button while the panel is visible.
        assert_eq!(
            board_recall_state(false, Placement::Side, false, true),
            None
        );
        assert_eq!(board_recall_state(false, Placement::Top, false, true), None);
        assert_eq!(
            board_recall_state(false, Placement::Full, false, true),
            None
        );
        // Subagent and flow tabs do not offer the empty-chat "Board" button.
        assert_eq!(
            board_recall_state(false, Placement::Thumbnail, false, false),
            None
        );
        assert_eq!(
            board_recall_state(false, Placement::Hidden, false, false),
            None
        );
        // A chat with boards uses the floating thumbnail instead of the footer button.
        assert_eq!(
            board_recall_state(true, Placement::Thumbnail, true, true),
            None
        );
        // Dismissed board shows the footer recall button with news state.
        assert_eq!(
            board_recall_state(true, Placement::Hidden, false, true),
            Some(false)
        );
        assert_eq!(
            board_recall_state(true, Placement::Hidden, true, true),
            Some(true)
        );
    }
}
