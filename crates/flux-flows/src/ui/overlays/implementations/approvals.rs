use flux_flow::{ApprovalResolution, ApprovalSummary};
use gpui::prelude::*;
use gpui::{AnyElement, Context, Div, FontWeight, SharedString, div, px};

use crate::model::summary::{now_unix, past_time_label};
use crate::service;
use crate::ui::editor::{FlowsView, PulseTab};
use crate::ui::inspector::insp_area;
use crate::ui::overlays::floating_bar;
use crate::ui::overlays::implementations::panels::list_note;
use crate::ui::overlays::truncate_preview;
use flux_base::components as ui;
use flux_base::i18n::tr;
use flux_base::icons::{IconName, icon};
use flux_base::theme::{self, UiColors};

/// The longest draft the card over the canvas shows whole.
const TOAST_DRAFT_CHARS: usize = 220;

impl FlowsView {
    /// The card of a draft of the open flow over the canvas, while the Pulse is closed and
    /// nothing else took the right side.
    pub(super) fn render_approval_toast(
        &self,
        top: f32,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if self.pulse_open || self.right_panel_open() || self.picker_open {
            return None;
        }
        let (draft, hidden) = {
            let model = self.model(cx)?;
            let state = model.read(cx).snapshot();
            let draft = state
                .pending_approvals
                .iter()
                .find(|draft| Some(&draft.flow_id) == self.selected_flow.as_ref())
                .cloned();
            (draft, state.private_approvals.len())
        };
        let card = match draft {
            Some(draft) => self.draft_card(&draft, true, ui, cx),
            None if hidden > 0 => hidden_card(hidden, ui).child(div().mt(px(9.)).flex().child(
                ui::text_button("toast-open-pulse-private", tr("Open Pulse"), false, ui).on_click(
                    cx.listener(|this, _, _, cx| this.open_pulse(PulseTab::Approvals, cx)),
                ),
            )),
            None => return None,
        };
        Some(
            div()
                .absolute()
                .top(px(top))
                .right(px(12.))
                .left(px(12.))
                .flex()
                .justify_end()
                .child(
                    floating_bar(ui::style(cx), ui)
                        .w(px(372.))
                        .max_w_full()
                        .p(px(12.))
                        .child(card),
                )
                .into_any_element(),
        )
    }

    /// The drafts that wait for a decision; the ones of hidden chats only as a number.
    pub(super) fn render_approvals(&self, ui: UiColors, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let (drafts, hidden) = self.model(cx).map_or_else(Default::default, |model| {
            let state = model.read(cx).snapshot();
            (
                state.pending_approvals.clone(),
                state.private_approvals.len(),
            )
        });
        if drafts.is_empty() && hidden == 0 {
            return vec![list_note(tr("No drafts awaiting approval."), ui).into_any_element()];
        }
        let framed = |card: Div| {
            div()
                .mt(px(4.))
                .mb(px(7.))
                .p(px(11.))
                .rounded(px(ui::RADIUS_MD))
                .border_1()
                .border_color(ui.elevated_border)
                .bg(ui.elevated)
                .child(card)
                .into_any_element()
        };
        let mut cards = Vec::with_capacity(drafts.len() + 1);
        if hidden > 0 {
            cards.push(framed(hidden_card(hidden, ui)));
        }
        for draft in &drafts {
            cards.push(framed(self.draft_card(draft, false, ui, cx)));
        }
        cards
    }

    /// A draft: where it goes, its text and what to do with it. The `short` one
    /// is over the canvas: it is edited in the Pulse.
    fn draft_card(
        &self,
        draft: &ApprovalSummary,
        short: bool,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Div {
        let id = draft.approval_id.clone();
        let editor = (!short)
            .then(|| self.draft_edits.get(&id).cloned())
            .flatten();
        let place: Vec<String> = [Some(draft.channel.clone()), draft.target.clone()]
            .into_iter()
            .flatten()
            .filter(|part| !part.trim().is_empty())
            .collect();
        div()
            .flex()
            .flex_col()
            .child(
                card_head(channel_icon(&draft.channel), draft.title.clone(), ui)
                    .when(draft.tainted, |head| {
                        head.child(ui::tag(tr("Foreign text"), ui))
                    })
                    .child(
                        div()
                            .flex_none()
                            .text_size(px(11.5))
                            .text_color(ui.text_muted)
                            .child(past_time_label(draft.created_at_unix, now_unix())),
                    ),
            )
            .when(!place.is_empty(), |card| {
                card.child(card_line(place.join(" · "), ui).truncate())
            })
            .child(match editor {
                Some(input) => insp_area(&input, 58., ui, cx).mt(px(8.)).into_any_element(),
                None => div()
                    .mt(px(8.))
                    .p(px(9.))
                    .rounded(px(ui::RADIUS_SM))
                    .bg(ui.input_background)
                    .border_1()
                    .border_color(ui.input_border)
                    .text_size(px(13.))
                    .line_height(px(18.))
                    .child(if short {
                        truncate_preview(&draft.draft_text, TOAST_DRAFT_CHARS)
                    } else {
                        draft.draft_text.clone()
                    })
                    .into_any_element(),
            })
            .child(self.draft_buttons(draft, short, ui, cx))
    }

    fn draft_buttons(
        &self,
        draft: &ApprovalSummary,
        short: bool,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Div {
        let place = if short { "toast" } else { "pulse" };
        let id = &draft.approval_id;
        let button_id = |what: &str| SharedString::from(format!("{place}-{what}-{id}"));
        let (send_id, reject_id) = (id.clone(), id.clone());
        let chat = self.draft_chat_step(draft, cx);
        div()
            .mt(px(9.))
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(6.))
            .child(
                ui::primary_button(button_id("send"), tr("Send"), true, ui).on_click(
                    cx.listener(move |this, _, _, cx| this.send_approval(send_id.clone(), cx)),
                ),
            )
            .when(short && draft.allow_edit, |row| {
                row.child(
                    ui::text_button("toast-open-pulse", tr("Edit in Pulse"), false, ui).on_click(
                        cx.listener(|this, _, _, cx| this.open_pulse(PulseTab::Approvals, cx)),
                    ),
                )
            })
            .child(
                ui::text_button(button_id("reject"), tr("Reject"), false, ui).on_click(
                    cx.listener(move |this, _, _, cx| {
                        if let Some(model) = this.model(cx) {
                            model.update(cx, |model, cx| {
                                model.resolve_approval(
                                    reject_id.clone(),
                                    ApprovalResolution::Reject,
                                    cx,
                                );
                            });
                        }
                    }),
                ),
            )
            .children(chat.map(|step| {
                let flow_id = draft.flow_id.clone();
                ui::quiet_button(button_id("chat"), tr("Chat ↗"), ui)
                    .ml_auto()
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.open_step_chat(&flow_id, step.clone(), window, cx);
                    }))
            }))
    }

    /// The conversation the draft came from, once its run is in the list.
    fn draft_chat_step(
        &self,
        draft: &ApprovalSummary,
        cx: &gpui::App,
    ) -> Option<flux_flow::AgentStepSession> {
        let model = self.model(cx)?;
        let model = model.read(cx);
        let run = model
            .recent_runs()
            .iter()
            .find(|run| run.run_id == draft.run_id)?;
        run.agent_steps.last().cloned()
    }
}

/// The mark of where a draft goes.
fn channel_icon(channel: &str) -> IconName {
    if channel.starts_with("FluxGram") {
        IconName::Send
    } else if channel.starts_with(tr("Yandex Tracker")) {
        IconName::Board
    } else {
        IconName::Shield
    }
}

/// The first line of a card: an icon and what it is about.
fn card_head(glyph: IconName, title: String, ui: UiColors) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(7.))
        .child(icon(glyph, ui.warning).size(px(15.)))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_size(px(13.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(title),
        )
}

fn card_line(text: String, ui: UiColors) -> Div {
    div()
        .mt(px(5.))
        .text_size(px(theme::TEXT_SM))
        .line_height(px(17.))
        .text_color(ui.text_muted)
        .child(text)
}

/// Drafts of hidden chats: how many wait and where they are answered, never what they say.
fn hidden_card(count: usize, ui: UiColors) -> Div {
    div()
        .flex()
        .flex_col()
        .child(card_head(IconName::Hidden, service::private_approval_title(count), ui))
        .child(card_line(
            tr(
                "Text and chat stay hidden here. Open the hidden chat in FluxGram after entering your passphrase to send or reject.",
            )
            .to_string(),
            ui,
        ))
}
