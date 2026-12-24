//! The messages that wait for the turn to end: rows above the field — to change, to take back, to
//! send at once.

use std::sync::Arc;

use flux_agent::{ImageAttachment, Priority, UserInput};
use gpui::prelude::*;
use gpui::{AnyElement, ClickEvent, Context, Image, ImageFormat, SharedString, div, px};

use crate::model::composer::{QueueFate, QueuedMessage, Returned, queue_fate, queued_messages};
use crate::model::transcript::leading_attachments;
use crate::session::Attachment;
use crate::ui::composer::{Composer, SendNow, Taken};
use flux_base::components::{self as ui, RADIUS_SM};
use flux_base::i18n::tr;
use flux_base::icons::{IconName, icon};
use flux_base::motion::Appear;
use flux_base::theme::UiColors;

const ROW_HEIGHT: f32 = 32.;
/// More rows than this scroll.
const ROWS_IN_SIGHT: f32 = 4.;
const GAP: f32 = 4.;

impl Composer {
    /// The rows above the field. A subagent's field has none: its messages go through the chat.
    fn waiting(&self, cx: &gpui::App) -> Vec<QueuedMessage> {
        if self.agent.is_some() {
            return Vec::new();
        }
        let mut waiting = queued_messages(&self.session.read(cx).model().entries);
        waiting.retain(|message| self.taken.iter().all(|taken| taken.uuid != message.uuid));
        waiting
    }

    /// ⌘↵ in the empty field: the first waiting message goes now. Whether there was one.
    pub(in crate::ui::composer) fn send_first_waiting(&mut self, cx: &mut Context<Self>) -> bool {
        let first = self.waiting(cx).into_iter().next();
        let any = first.is_some();
        if let Some(message) = first {
            self.take_waiting(message, true, cx);
        }
        any
    }

    /// Takes a message out of the queue: to send it at once, or back into the field. It is done
    /// when the agent lets it go ([`Self::settle_taken`]) — its turn may begin meanwhile.
    fn take_waiting(&mut self, message: QueuedMessage, now: bool, cx: &mut Context<Self>) {
        let QueuedMessage { uuid, input, .. } = message;
        self.taken.push(Taken {
            uuid: uuid.clone(),
            input,
            now,
        });
        self.session
            .update(cx, |session, cx| session.cancel_queued(&uuid, cx));
        self.settle_taken(cx);
        cx.notify();
    }

    /// The agent answered about the messages taken out: what it let go is sent or comes back.
    pub(in crate::ui::composer) fn settle_taken(&mut self, cx: &mut Context<Self>) {
        for taken in std::mem::take(&mut self.taken) {
            let fate = {
                let model = self.session.read(cx).model();
                queue_fate(&model.entries, &model.status, &taken.uuid)
            };
            match fate {
                QueueFate::Waiting => self.taken.push(taken),
                QueueFate::Gone => {}
                QueueFate::Out if taken.now => {
                    let working = self.session.read(cx).model().is_working();
                    let input = UserInput {
                        priority: working.then_some(Priority::Now),
                        ..taken.input
                    };
                    self.session
                        .update(cx, |session, cx| session.send(input, cx));
                }
                QueueFate::Out => {
                    let returned = match self.recall(&taken.input) {
                        Some(returned) => returned,
                        None => returned(&taken.input),
                    };
                    self.put_back(vec![returned], cx);
                }
            }
        }
    }

    pub(in crate::ui::composer) fn render_queue(
        &self,
        narrow: bool,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let waiting = self.waiting(cx);
        if waiting.is_empty() {
            return None;
        }
        let rows: Vec<AnyElement> = waiting
            .into_iter()
            .enumerate()
            .map(|(index, message)| self.render_waiting(index, message, narrow, ui, cx))
            .collect();
        Some(
            div()
                .id("claude-queue")
                .mx(px(10.))
                .mb(px(6.))
                .max_h(px(ROWS_IN_SIGHT * (ROW_HEIGHT + GAP)))
                .flex()
                .flex_col()
                .gap(px(GAP))
                .overflow_y_scroll()
                .children(rows)
                .into_any_element(),
        )
    }

    fn render_waiting(
        &self,
        index: usize,
        message: QueuedMessage,
        narrow: bool,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let id: SharedString = format!("claude-queued-{}", message.uuid).into();
        let lead = match narrow {
            false => ui::tag(tr("Queued"), ui).into_any_element(),
            true => icon(IconName::Clock, ui.text_muted)
                .size(px(13.))
                .flex_none()
                .into_any_element(),
        };
        let pictures = (message.pictures > 0).then(|| {
            div()
                .flex()
                .flex_none()
                .items_center()
                .gap(px(3.))
                .text_color(ui.text_muted)
                .child(icon(IconName::Paperclip, ui.text_muted).size(px(12.)))
                .child(message.pictures.to_string())
        });
        // ⌘↵ takes the first one.
        let keys =
            (index == 0).then(|| ui::shortcut_for(&SendNow, cx).unwrap_or_else(|| "⌘↵".into()));
        let button = |name: &'static str, glyph: IconName, tip: &str, keys| {
            ui::icon_button((name, index), glyph, ui)
                .size(px(24.))
                .flex_none()
                .tooltip(ui::tooltip(tip.to_string(), keys))
        };
        let (to_change, to_send) = (message.clone(), message.clone());
        let uuid = message.uuid;
        let row = div()
            .h(px(ROW_HEIGHT))
            .pl(px(9.))
            .pr(px(4.))
            .flex()
            .flex_none()
            .items_center()
            .gap(px(8.))
            .rounded(px(RADIUS_SM))
            .bg(ui.hover)
            .text_size(px(12.5))
            .text_color(ui.text_soft)
            .child(lead)
            .child(div().flex_1().min_w_0().truncate().child(message.preview))
            .children(pictures)
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .child(
                        button(
                            "claude-queued-send",
                            IconName::ArrowUp,
                            tr("Send Now"),
                            keys,
                        )
                        .on_click(cx.listener(
                            move |this, _: &ClickEvent, window, cx| {
                                this.take_waiting(to_send.clone(), true, cx);
                                this.focus(window, cx);
                            },
                        )),
                    )
                    .child(
                        button("claude-queued-edit", IconName::Pencil, tr("Change"), None)
                            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                                this.take_waiting(to_change.clone(), false, cx);
                                this.focus(window, cx);
                            })),
                    )
                    .child(
                        button(
                            "claude-queued-drop",
                            IconName::Close,
                            tr("Don't Send"),
                            None,
                        )
                        .on_click(cx.listener(
                            move |this, _: &ClickEvent, window, cx| {
                                this.session
                                    .update(cx, |session, cx| session.cancel_queued(&uuid, cx));
                                this.focus(window, cx);
                            },
                        )),
                    ),
            );
        Appear::slide(0., 6.).apply(id, row)
    }
}

/// A message the field no longer remembers as it was written: its text, a plugin's texts and
/// pictures apart again.
fn returned(input: &UserInput) -> Returned {
    let (attachments, text) = leading_attachments(&input.text);
    let picture = |image: &ImageAttachment| {
        let format = ImageFormat::from_mime_type(&image.media_type)?;
        Some(Arc::new(Image::from_bytes(format, image.data.to_vec())))
    };
    Returned {
        text: text.to_string(),
        images: input.images.iter().filter_map(picture).collect(),
        attachments: attachments
            .into_iter()
            .map(|block| Attachment {
                label: block.label.to_string(),
                markdown: block.text.to_string(),
            })
            .collect(),
    }
}
