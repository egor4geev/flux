//! Chat-side controller for board page annotations (part 4.1): manages the GPUI note input
//! entity, syncs staged annotation chips with the chat's own composer, and guarantees that
//! cancelling or switching tabs/boards never sends anything.

use std::rc::Rc;

use flux_board::{AnnotationDraft, BoardCommand};
use gpui::prelude::*;
use gpui::{AnyElement, App, Context, Entity, Focusable, KeyDownEvent, Window, div};

use crate::ui::chat::AgentChat;
use crate::ui::composer::{AnnotationsSentCallback, RemoveAnnotationCallback};
use flux_base::i18n::tr;
use flux_base::input::TextInput;

impl AgentChat {
    /// A reply can enrich a still-open note but cannot stage or submit one.
    pub fn preview_element(
        &mut self,
        revision: u64,
        x: f32,
        y: f32,
        payload: String,
        cx: &mut Context<Self>,
    ) {
        let Some(board) = self
            .visible_board(cx)
            .filter(|b| b.revision() == revision && self.board.annotating_board(b))
        else {
            return;
        };
        let ordinary = board.document().preview().is_none();
        let board_id = board.id().to_owned();
        if self.board.annotation_draft().is_none() {
            if self.board.highlight_element(&payload, x, y) {
                cx.notify();
            }
            return;
        }
        let Some(mut draft) = self
            .board
            .annotation_draft()
            .filter(|d| d.board_id == board_id && d.x == x && d.y == y)
            .cloned()
        else {
            return;
        };
        if payload.len() <= 4096 {
            self.board.highlight_element(&payload, x, y);
            draft.element = if ordinary {
                serde_json::from_str::<serde_json::Value>(&payload)
                    .ok()
                    .and_then(|v| {
                        let css = v["css"].as_str()?;
                        Some(serde_json::json!({"css":css}).to_string())
                    })
            } else {
                Some(payload)
            };
        }
        self.board.set_annotation_draft(Some(draft));
        cx.notify();
    }

    /// Whether this chat is currently in board annotation mode.
    pub fn is_board_annotating(&self) -> bool {
        self.board.is_annotating()
    }

    /// Exits annotation mode and discards any uncommitted note draft without sending anything
    /// (called on Cancel, Esc, board switch, or chat tab switch).
    pub fn cancel_board_annotation(&mut self, cx: &mut Context<Self>) {
        if !self.board.is_annotating() && self.board.annotation_draft().is_none() {
            return;
        }
        self.board.end_annotation();
        self.clear_annotation_input(cx);
        cx.notify();
    }

    pub(super) fn sync_annotation_target(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.board.is_annotating()
            && !self
                .visible_board(cx)
                .is_some_and(|board| self.board.annotating_board(board))
        {
            let had_focus = self
                .annotation_input
                .as_ref()
                .is_some_and(|input| input.focus_handle(cx).is_focused(window));
            self.cancel_board_annotation(cx);
            if had_focus {
                self.focus_composer(window, cx);
            }
        }
    }

    pub(in crate::ui::chat) fn handle_annotation_command(
        &mut self,
        cmd: &BoardCommand,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        match cmd {
            BoardCommand::ToggleAnnotate => {
                if self.board.is_annotating() {
                    self.board.end_annotation();
                    self.clear_annotation_input(cx);
                    self.focus_composer(window, cx);
                } else if !self.view_only
                    && self.board.save_board_id().is_none()
                    && let Some(board) = self.visible_board(cx)
                {
                    self.board.close_menu();
                    self.board.begin_annotation(board);
                    self.request_current_snapshot(window, cx);
                    if !self.contains_focus(window, cx) {
                        self.focus_composer(window, cx);
                    }
                }
                true
            }
            BoardCommand::CancelAnnotate => {
                self.board.end_annotation();
                self.clear_annotation_input(cx);
                self.focus_composer(window, cx);
                true
            }
            BoardCommand::HoverAnnotationSpot { x, y } => {
                if self.board.annotation_draft().is_none()
                    && let Some(b) = self
                        .visible_board(cx)
                        .filter(|b| self.board.annotating_board(b))
                {
                    self.board.emit_host_event(
                        flux_board::BoardHostEvent::Inspect {
                            revision: b.revision(),
                            x: *x,
                            y: *y,
                        },
                        window,
                        cx,
                    );
                }
                true
            }
            BoardCommand::PickAnnotationSpot { x, y } => {
                self.pick_spot(*x, *y, window, cx);
                true
            }
            BoardCommand::CancelAnnotationDraft => {
                self.handle_annotation_escape(window, cx);
                true
            }
            BoardCommand::CommitAnnotationDraft => {
                self.commit_annotation_draft(window, cx);
                true
            }
            BoardCommand::RemoveAnnotation(id) => {
                if self.board.remove_annotation(*id) {
                    self.sync_composer_annotations(cx);
                }
                true
            }
            _ => false,
        }
    }

    pub(in crate::ui::chat) fn on_board_removed_annotations(
        &mut self,
        board_id: &str,
        cx: &mut Context<Self>,
    ) {
        if self.board.is_annotating_id(board_id) {
            self.board.end_annotation();
            self.clear_annotation_input(cx);
        }
        if self.board.remove_annotations_for_board(board_id) {
            self.sync_composer_annotations(cx);
        }
    }

    pub(in crate::ui::chat) fn render_annotation_input(
        &self,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let input = self.annotation_input.as_ref()?;
        self.board.annotation_draft()?;
        Some(
            div()
                .w_full()
                .on_key_down(cx.listener(|chat, event: &KeyDownEvent, window, cx| {
                    if event.keystroke.key == "enter"
                        && !event.keystroke.modifiers.shift
                        && !event.keystroke.modifiers.platform
                        && !event.keystroke.modifiers.control
                    {
                        cx.stop_propagation();
                        chat.commit_annotation_draft(window, cx);
                    } else if event.keystroke.key == "escape" {
                        cx.stop_propagation();
                        chat.handle_annotation_escape(window, cx);
                    }
                }))
                .child(input.clone())
                .into_any_element(),
        )
    }

    pub(in crate::ui::chat) fn handle_annotation_escape(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.board.annotation_draft().is_some() {
            self.board.set_annotation_draft(None);
            self.clear_annotation_input(cx);
            self.focus_composer(window, cx);
            cx.notify();
            return true;
        }
        if self.board.is_annotating() {
            self.board.end_annotation();
            self.clear_annotation_input(cx);
            self.focus_composer(window, cx);
            cx.notify();
            return true;
        }
        false
    }

    fn ensure_annotation_input(&mut self, cx: &mut Context<Self>) -> Entity<TextInput> {
        if let Some(input) = &self.annotation_input {
            return input.clone();
        }
        let input = cx.new(|cx| TextInput::new(tr("What should change here?"), cx));
        self.annotation_input = Some(input.clone());
        input
    }

    fn clear_annotation_input(&self, cx: &mut Context<Self>) {
        if let Some(input) = &self.annotation_input {
            input.update(cx, |input, cx| input.set_text("", cx));
        }
    }

    fn commit_annotation_draft(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.sync_annotation_target(window, cx);
        let Some(draft) = self.board.annotation_draft().cloned() else {
            return;
        };
        let raw = self
            .annotation_input
            .as_ref()
            .map(|input| input.read(cx).text())
            .unwrap_or_default();
        if self
            .board
            .add_annotation(draft.board_id, draft.board_title, draft.x, draft.y, &raw)
            .is_some()
        {
            self.clear_annotation_input(cx);
            self.sync_composer_annotations(cx);
            self.focus_composer(window, cx);
            cx.notify();
        }
    }

    fn sync_composer_annotations(&mut self, cx: &mut Context<Self>) {
        let annotations = self.board.annotations().to_vec();
        let weak_rm = cx.weak_entity();
        let on_remove: Option<RemoveAnnotationCallback> = (!annotations.is_empty()).then(|| {
            Rc::new(move |id: u64, window: &mut Window, cx: &mut App| {
                weak_rm
                    .update(cx, |chat, cx| {
                        chat.apply_board_command(BoardCommand::RemoveAnnotation(id), window, cx);
                    })
                    .ok();
            }) as RemoveAnnotationCallback
        });
        let weak_sent = cx.weak_entity();
        let on_sent: Option<AnnotationsSentCallback> = (!annotations.is_empty()).then(|| {
            Rc::new(move |_window: &mut Window, cx: &mut App| {
                weak_sent
                    .update(cx, |chat, cx| {
                        let _ = chat.board.take_annotations();
                        chat.clear_annotation_input(cx);
                        cx.notify();
                    })
                    .ok();
            }) as AnnotationsSentCallback
        });
        self.composer.update(cx, |composer, cx| {
            composer.set_board_annotations(annotations, on_remove, on_sent, cx);
        });
    }
}

impl AgentChat {
    fn pick_spot(&mut self, x: f32, y: f32, window: &mut Window, cx: &mut Context<Self>) {
        if !self.board.is_annotating() {
            return;
        }
        let current = self
            .visible_board(cx)
            .filter(|b| self.board.annotating_board(b) && self.board.snapshot_size_for(b).is_some())
            .map(|b| {
                (
                    b.id().to_string(),
                    b.title().to_string(),
                    b.revision(),
                    b.snapshot()
                        .filter(|s| b.document().preview().is_some() && s.len() <= 4 * 1024 * 1024)
                        .cloned(),
                )
            });
        if let Some((board_id, board_title, revision, screenshot)) = current {
            self.board.set_annotation_draft(Some(AnnotationDraft {
                element: None,
                screenshot,
                board_id,
                board_title,
                x,
                y,
            }));
            {
                self.board.emit_host_event(
                    flux_board::BoardHostEvent::Inspect { revision, x, y },
                    window,
                    cx,
                );
            }
            let input = self.ensure_annotation_input(cx);
            input.update(cx, |input, cx| input.set_text("", cx));
            window.focus(&input.focus_handle(cx));
        }
    }
}
