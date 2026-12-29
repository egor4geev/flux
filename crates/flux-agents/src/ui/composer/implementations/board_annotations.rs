//! Staged board annotations displayed as numbered chips above the composer and sent explicitly
//! with the "From the board" header into this chat's session (part 4.1).

use flux_agent::{ImageAttachment, Priority, UserInput};
use flux_board::{BoardAnnotation, format_board_annotations_message, format_spot_coords};
use gpui::prelude::*;
use gpui::{AnyElement, ClickEvent, Context, FontWeight, SharedString, Window, div, px};

use crate::model::composer::Returned;
use crate::session::with_attachments;
use crate::ui::composer::{AnnotationsSentCallback, Chips, Composer, RemoveAnnotationCallback};
use flux_base::components::{self as ui, RADIUS_SM};
use flux_base::i18n::{tr, trf};
use flux_base::icons::IconName;
use flux_base::motion::{self, Appear};
use flux_base::region_guard;
use flux_base::theme::{self, UiColors};

const NOTE_CHIP_HEIGHT: f32 = 28.;
const NOTE_CHIP_MAX_WIDTH: f32 = 300.;

impl Composer {
    /// Updates staged board annotations shown as chips above the input field.
    pub(crate) fn set_board_annotations(
        &mut self,
        annotations: Vec<BoardAnnotation>,
        on_remove: Option<RemoveAnnotationCallback>,
        on_sent: Option<AnnotationsSentCallback>,
        cx: &mut Context<Self>,
    ) {
        self.board_annotations = annotations;
        self.on_remove_annotation = on_remove;
        self.on_annotations_sent = on_sent;
        cx.notify();
    }

    pub(in crate::ui::composer) fn render_board_annotation_chips(
        &self,
        annotations: &[BoardAnnotation],
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let narrow = self.narrow();
        annotations
            .iter()
            .enumerate()
            .map(|(index, note)| {
                let id = note.id;
                let coords = format_spot_coords(note.x, note.y);
                let tip = format!(
                    "{}\n{}",
                    trf("Board note · {0} ({1})", &[&note.board_title, &coords]),
                    note.text
                );
                let remove = ui::icon_button(("claude-board-note-remove", id), IconName::Close, ui)
                    .size(px(20.))
                    .flex_none()
                    .tooltip(ui::tooltip(tr("Remove"), None))
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        cx.stop_propagation();
                        if let Some(cb) = this.on_remove_annotation.clone() {
                            // The chat synchronizes chips back into this composer.
                            window.defer(cx, move |window, cx| cb(id, window, cx));
                        }
                    }));
                let badge = div()
                    .flex_none()
                    .size(px(17.))
                    .rounded_full()
                    .bg(ui.accent)
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(10.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(ui.accent_label())
                    .child((index + 1).to_string());
                let chip = div()
                    .id(("claude-board-note-chip", id))
                    .h(px(NOTE_CHIP_HEIGHT))
                    .max_w(px(NOTE_CHIP_MAX_WIDTH))
                    .pl(px(5.))
                    .pr(px(3.))
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .rounded(px(RADIUS_SM))
                    .bg(ui.hover)
                    .border_1()
                    .border_color(ui.divider)
                    .text_size(px(theme::TEXT_SM))
                    .tooltip(ui::tooltip(tip, None))
                    .child(badge)
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(ui.foreground)
                            .child(SharedString::from(note.text.clone())),
                    )
                    .when(!narrow, |el| {
                        el.child(
                            div()
                                .flex_none()
                                .text_size(px(theme::TEXT_XS))
                                .text_color(ui.text_muted)
                                .child(coords),
                        )
                    })
                    .child(remove);
                Appear::pop((0.5, 0.5)).apply(("claude-board-note-appear", id), chip)
            })
            .collect()
    }

    fn annotation_images(&self) -> Vec<ImageAttachment> {
        let mut images: Vec<_> = self
            .images
            .iter()
            .map(|image| ImageAttachment {
                media_type: image.format.mime_type().to_string(),
                data: image.bytes.clone().into(),
            })
            .collect();
        let mut seen: Vec<&std::sync::Arc<[u8]>> = Vec::new();
        let mut left = 8 * 1024 * 1024;
        for bytes in self
            .board_annotations
            .iter()
            .filter_map(|note| note.screenshot.as_ref())
        {
            if bytes.len() > left
                || seen
                    .iter()
                    .any(|other| std::sync::Arc::ptr_eq(bytes, other))
            {
                continue;
            }
            left -= bytes.len();
            seen.push(bytes);
            images.push(ImageAttachment {
                media_type: "image/png".into(),
                data: bytes.to_vec().into(),
            });
        }
        images
    }

    fn append_board_evidence(&self, message: &mut String, cx: &Context<Self>) -> Option<String> {
        let local = self
            .board_annotations
            .iter()
            .any(|a| a.board_id == flux_board::PREVIEW_ID);
        // Keep ordinary pins usable in every mode. Only share the optional
        // selector through the guarded, untrusted evidence channel.
        let evidence = if local || self.session.read(cx).allows_preview_data() {
            flux_board::preview_evidence(&self.board_annotations)
        } else {
            None
        };
        if evidence.is_some() {
            message.push_str("\n\n");
            message.push_str(if local {
                tr("Local preview attached")
            } else {
                tr("Board element attached")
            });
        }
        evidence
    }

    /// Sends staged board annotations (plus optional typed note) explicitly into this chat's
    /// session, tagged with "From the board". Returns `true` if handled.
    pub(in crate::ui::composer) fn send_board_annotations(
        &mut self,
        body: &str,
        priority: Option<Priority>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.board_annotations.is_empty() || self.editing.is_some() || body.starts_with('/') {
            return false;
        }
        let agent_id = self.session.read(cx).agent_id().clone();
        if region_guard::verdict_for(agent_id.as_str(), cx).blocks() {
            return true;
        }
        let Some(formatted) = format_board_annotations_message(
            &self.board_annotations,
            body,
            |title| trf("From the board · “{0}”", &[&title]),
            |title, count| {
                trf(
                    "From the board · “{0}” (notes: {1})",
                    &[&title, &count.to_string()],
                )
            },
        ) else {
            return false;
        };
        let mut message = String::new();
        if let Some(context) = self.shown_context() {
            message.push_str(&context.mention());
            message.push(' ');
        }
        message.push_str(&formatted);
        let evidence = self.append_board_evidence(&mut message, cx);
        let written = message.clone();
        if let Some(agent) = &self.agent {
            message = agent.message(&message);
        }
        let attach = !self.attachments.is_empty();
        if attach {
            message = with_attachments(&self.attachments, &message);
        }
        let images = self.annotation_images();
        let working = self.session.read(cx).model().is_working();
        let priority = priority.filter(|_| working && self.agent.is_none());
        let input = UserInput {
            text: message,
            images,
            priority,
        };
        let sent = input.text.clone();
        let before = self.session.read(cx).model().entries.len();
        let blocked = evidence.is_some() && !self.session.read(cx).allows_preview_data();
        self.session.update(cx, |session, cx| match evidence {
            Some(data) => session.send_preview_note(input, data, cx),
            None => session.send(input, cx),
        });
        let session = self.session.read(cx);
        if blocked || (session.model().entries.len() == before && !session.waits_for_region()) {
            return true;
        }
        flux_base::telemetry::record(flux_base::telemetry::Metric::BoardInspectorSend);
        let sent_attachments = self.sent_attachments(attach);
        self.remember_sent(
            sent,
            Returned {
                text: written,
                images: self.images.clone(),
                attachments: sent_attachments.clone(),
            },
        );
        let leaving = Chips {
            context: self.shown_context().cloned(),
            attachments: sent_attachments,
            images: self.images.clone(),
            board_annotations: std::mem::take(&mut self.board_annotations),
            notice: self.notice.clone(),
        };
        self.input.update(cx, |input, cx| input.set_text("", cx));
        self.images.clear();
        if attach {
            self.attachments.clear();
        }
        self.context_hidden = true;
        self.notice = None;
        self.chips_leaving =
            (motion::enabled() && !leaving.is_empty() && self.attachments.is_empty())
                .then(|| motion::Leaving::new(leaving));
        if let Some(cb) = self.on_annotations_sent.clone() {
            cb(window, cx);
        }
        self.close_suggestions(cx);
        self.focus(window, cx);
        cx.notify();
        true
    }
}
