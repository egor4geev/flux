//! The card over the output of a failed test: what goes to the agent, word for word, and where to.

use gpui::prelude::*;
use gpui::{AnyElement, Context, Div, FontWeight, div, px};

use crate::base::components as ui;
use crate::base::icons::{IconName, icon};
use crate::base::theme::{self, Theme, UiColors};
use crate::i18n::{file_size, tr, trf};
use crate::run::actions::{CloseCard, SendCard};
use crate::run::ui::panel::{FailureCard, RunPanel};

/// The names of chats are cut on the button.
const CHAT_NAME: usize = 28;

impl RunPanel {
    /// Under the bar over the output (`top`), as tall as it needs and the panel lets.
    pub(in crate::run::ui::panel) fn render_card(
        &self,
        card: &FailureCard,
        top: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ui = Theme::ui(cx);
        let size = card.snapshot.as_ref().map(|it| file_size(it.bytes as u64));
        let head = div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(7.))
            .child(icon(IconName::Agents, ui.accent).flex_none().size(px(14.)))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(tr("Send failed test to Agent")),
            )
            .children(size.map(|size| ui::badge(size, ui.accent)))
            .child(
                ui::icon_button("run-card-close", IconName::Close, ui)
                    .tooltip(ui::tooltip(tr("Cancel"), ui::shortcut_for(&CloseCard, cx)))
                    .on_click(cx.listener(|this, _, window, cx| this.close_card(window, cx))),
            );
        let text = match &card.snapshot {
            Some(snapshot) => snapshot.text.trim_end().to_string(),
            None => "…".to_string(),
        };
        let snapshot = div()
            .id("run-card-text")
            .flex_initial()
            .min_h(px(34.))
            // Both ways: gpui cuts at the outer edge of the border otherwise, and a line peeks out.
            .overflow_x_hidden()
            .overflow_y_scroll()
            .track_scroll(&card.scroll)
            .px(px(10.))
            .py(px(8.))
            .rounded(px(7.))
            .bg(ui.editor)
            .border_1()
            .border_color(ui.divider)
            .font_family(theme::code_font())
            .text_size(px(theme::TEXT_XS))
            .text_color(ui.text_soft)
            .child(text);
        let card = div()
            .id("run-card")
            .key_context("RunFailureCard")
            .track_focus(&self.handoff.card_focus)
            .on_action(cx.listener(|this, _: &CloseCard, window, cx| this.close_card(window, cx)))
            .on_action(cx.listener(|this, _: &SendCard, _, cx| this.send_card(false, cx)))
            .occlude()
            .flex_initial()
            .min_h_0()
            .flex()
            .flex_col()
            .gap(px(8.))
            .px(px(12.))
            .py(px(10.))
            .rounded(px(ui::RADIUS_MD))
            .bg(ui.elevated)
            .border_1()
            .border_color(UiColors::tint(ui.accent, 0.52))
            .shadow(ui::island_shadow(ui))
            .text_size(px(theme::TEXT_SM))
            .text_color(ui.foreground)
            .child(head)
            .child(self.render_about(ui))
            .child(snapshot)
            .child(self.render_ways(card.snapshot.is_some(), cx));
        div()
            .absolute()
            .top(px(top + 6.))
            .bottom(px(8.))
            .left(px(10.))
            .right(px(10.))
            .flex()
            .flex_col()
            .child(card)
            .into_any_element()
    }

    /// What the text under it is; instead of that, why it can't go, in the words of who refuses.
    fn render_about(&self, ui: UiColors) -> Div {
        let line = div().flex_none().flex().items_start().gap(px(6.));
        let Some(refusal) = self.handoff.target.refusal() else {
            return line
                .text_size(px(11.5))
                .text_color(ui.text_muted)
                .child(tr("This goes to the chat, signed “From tests”:"));
        };
        let sign = icon(IconName::Warning, ui.warning).size(px(14.));
        line.child(sign.flex_none().mt(px(1.)))
            .child(div().flex_1().min_w_0().child(refusal.to_string()))
    }

    /// To the chat in front, to a new one, or not at all.
    fn render_ways(&self, ready: bool, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let ui = Theme::ui(cx);
        let target = &self.handoff.target;
        let to_chat = target.chat.as_ref().map(|(_, chat)| {
            let ready = ready && target.chat_refuses.is_none();
            let label = trf("Send to “{0}”", &[&cut(chat)]);
            ui::primary_button("run-card-send", label, ready, ui)
                .h(px(26.))
                .when(ready, |button| {
                    button.on_click(cx.listener(|this, _, _, cx| this.send_card(false, cx)))
                })
        });
        let new_ready = ready && target.new_refuses.is_none();
        let new = match &target.chat {
            Some(_) if new_ready => {
                ui::text_button("run-card-new", tr("New agent chat"), false, ui).into()
            }
            Some(_) => None,
            None => Some(ui::primary_button(
                "run-card-new",
                tr("New agent chat"),
                new_ready,
                ui,
            )),
        };
        let new = new.map(|button| {
            button.h(px(26.)).when(new_ready, |button| {
                button.on_click(cx.listener(|this, _, _, cx| this.send_card(true, cx)))
            })
        });
        div()
            .flex_none()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(7.))
            .children(to_chat)
            .children(new)
            .child(
                ui::quiet_button("run-card-cancel", tr("Cancel"), ui)
                    .h(px(26.))
                    .on_click(cx.listener(|this, _, window, cx| this.close_card(window, cx))),
            )
    }
}

fn cut(name: &str) -> String {
    match name.char_indices().nth(CHAT_NAME) {
        Some((end, _)) => format!("{}…", name[..end].trim_end()),
        None => name.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_name_of_a_chat_is_cut_by_letters() {
        assert_eq!(cut("Правка парсера"), "Правка парсера");
        let long = "Почини разбор строк с кавычками в парсере";
        assert_eq!(cut(long), "Почини разбор строк с кавычк…");
    }
}
