use flux_plugin::api::events::UiEvent;
use flux_plugin::api::ui::{MessageTranscript, TranscriptState};
use gpui::prelude::*;
use gpui::{AnyElement, ClickEvent, ClipboardItem, Context, MouseButton, SharedString, div, px};

use crate::base::components as ui;
use crate::base::icons::{IconName, icon};
use crate::base::theme::UiColors;
use crate::i18n::tr;
use crate::model::conversation::view::TranscriptOverlay;
use crate::ui::conversation::view::{
    BUBBLE_PADDING_TOP, BUBBLE_PADDING_X, BUBBLE_RADIUS, BUBBLE_SHARE, Conversation, LINE_HEIGHT,
    Look, TEXT_SIZE,
};

/// `→A`.
const TRANSCRIPT_BUTTON: f32 = 24.;

/// The widest the text of a round video is.
const BARE_TRANSCRIPT: f32 = 300.;

impl Conversation {
    // --- Changes ---

    /// Applies transcript overlay updates for messages in this conversation (API 0.10).
    pub fn apply_transcripts(&mut self, items: Vec<MessageTranscript>, cx: &mut Context<Self>) {
        if items.is_empty() {
            return;
        }
        let mut changed = false;
        let mut remeasure = Vec::new();
        for item in items {
            let prev = self.transcripts.get(&item.message);
            let collapsed = match prev {
                Some(prev)
                    if prev.state == TranscriptState::Ready
                        && item.state == TranscriptState::Ready =>
                {
                    prev.collapsed
                }
                _ => false,
            };
            let next = TranscriptOverlay {
                state: item.state,
                text: item.text,
                action: item.action,
                collapsed,
            };
            if prev == Some(&next) {
                continue;
            }
            let layout_changed =
                prev.is_some_and(TranscriptOverlay::expands_layout) || next.expands_layout();
            if layout_changed {
                remeasure.push(item.message.clone());
            }
            self.transcripts.insert(item.message, next);
            changed = true;
        }
        for id in &remeasure {
            if let Some(ix) = self.position(id) {
                self.remeasure(ix);
            }
        }
        if changed {
            cx.notify();
        }
    }

    /// Removes transcript overlays for the given message ids (API 0.10).
    pub fn clear_transcripts(&mut self, messages: &[String], cx: &mut Context<Self>) {
        let mut any = false;
        for id in messages {
            if let Some(removed) = self.transcripts.remove(id) {
                any = true;
                if removed.expands_layout()
                    && let Some(ix) = self.position(id)
                {
                    self.remeasure(ix);
                }
            }
        }
        if any {
            cx.notify();
        }
    }

    pub(in crate::ui::conversation::view) fn toggle_transcript(
        &mut self,
        message_id: &str,
        cx: &mut Context<Self>,
    ) {
        if let Some(entry) = self.transcripts.get_mut(message_id)
            && entry.state == TranscriptState::Ready
        {
            entry.collapsed = !entry.collapsed;
            if let Some(ix) = self.position(message_id) {
                self.remeasure(ix);
            }
            cx.notify();
        }
    }

    /// The `→A` beside a voice message's length or under a round video: asks for the text, shows
    /// it and hides it (API 0.10).
    pub(in crate::ui::conversation::view) fn render_transcript_button(
        &self,
        id: &str,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let entry = self.transcripts.get(id)?;
        let state = entry.state;
        let shown = state == TranscriptState::Ready && !entry.collapsed;
        let color = match state {
            TranscriptState::Failed => ui.error,
            _ if shown => ui.accent_text,
            _ => ui.text_muted,
        };
        let tooltip: SharedString = match state {
            TranscriptState::Idle => tr("Convert to text").into(),
            TranscriptState::Pending => tr("Transcribing…").into(),
            TranscriptState::Failed => entry
                .text
                .clone()
                .filter(|text| !text.trim().is_empty())
                .map_or_else(|| tr("Retry").into(), SharedString::from),
            TranscriptState::Ready if entry.collapsed => tr("Show text").into(),
            TranscriptState::Ready => tr("Hide text").into(),
        };
        let glyph = match state {
            TranscriptState::Pending => ui::pulse_dot(
                SharedString::from(format!("fg-tr-busy-{id}")),
                7.,
                ui.accent_text,
            ),
            _ => icon(IconName::Transcribe, color)
                .size(px(14.))
                .into_any_element(),
        };
        let (message, action) = (id.to_string(), entry.action.clone());
        let button = div()
            .id(SharedString::from(format!("fg-tr-btn-{id}")))
            .flex_none()
            .size(px(TRANSCRIPT_BUTTON))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(ui::RADIUS_SM))
            .when(state != TranscriptState::Pending, |button| {
                button
                    .cursor_pointer()
                    .hover(move |style| style.bg(ui.hover))
            })
            .tooltip(ui::tooltip(tooltip, None))
            .child(glyph)
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                cx.stop_propagation();
                match state {
                    TranscriptState::Idle | TranscriptState::Failed => {
                        let event = UiEvent::MessageAction((message.clone(), action.clone()));
                        this.emit(event, cx);
                    }
                    TranscriptState::Ready => this.toggle_transcript(&message, cx),
                    TranscriptState::Pending => {}
                }
            }));
        Some(button.into_any_element())
    }

    /// The text of a voice message under it, a line between them; without its part in the message
    /// (`button_missing`) — the `→A` here (API 0.10).
    pub(in crate::ui::conversation::view) fn render_transcript(
        &self,
        id: &str,
        bare: bool,
        button_missing: bool,
        look: &Look,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let ui = look.ui;
        let entry = self.transcripts.get(id)?;
        if entry.state != TranscriptState::Ready || entry.collapsed {
            return button_missing
                .then(|| self.render_transcript_button(id, ui, cx))
                .flatten()
                .map(|button| div().flex().child(button).into_any_element());
        }
        let text = entry.text.clone().unwrap_or_default();
        let copied = text.clone();
        let copy = div()
            .id(SharedString::from(format!("fg-tr-copy-{id}")))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .size(px(20.))
            .rounded(px(ui::RADIUS_XS))
            .hover(|style| style.bg(ui.hover))
            .cursor_pointer()
            .tooltip(ui::tooltip(tr("Copy"), None))
            .child(icon(IconName::Copy, ui.text_muted).size(px(12.)))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(move |_, _, cx| {
                cx.stop_propagation();
                cx.write_to_clipboard(ClipboardItem::new_string(copied.clone()));
            });
        let row = div()
            .min_w_0()
            .mt(px(7.))
            .mb(px(2.))
            .flex()
            .items_start()
            .gap(px(6.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(px(TEXT_SIZE))
                    .line_height(px(LINE_HEIGHT))
                    .text_color(ui.foreground)
                    .child(text),
            )
            .child(copy);
        let row = match bare {
            // Under a round video, a bubble of its own.
            true => row
                .w(px((look.column * BUBBLE_SHARE).min(BARE_TRANSCRIPT)))
                .px(px(BUBBLE_PADDING_X))
                .py(px(BUBBLE_PADDING_TOP))
                .rounded(px(BUBBLE_RADIUS))
                .bg(UiColors::tint(ui.foreground, 0.06)),
            false => row.pt(px(7.)).border_t_1().border_color(ui.divider),
        };
        Some(row.into_any_element())
    }
}
