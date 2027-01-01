//! The note on top of a chat whose call Flux has refused: it has read a text from outside. Shown
//! after a refusal only, and gone with its cross: reading the web by itself is nothing to warn of.

use gpui::prelude::*;
use gpui::{AnyElement, ClickEvent, Context, FontWeight, Window, div, px};

use crate::api::AgentChatEvent;
use crate::model::transcript::why_blocked;
use crate::ui::chat::AgentChat;
use flux_base::components as ui;
use flux_base::i18n::tr;
use flux_base::icons::{IconName, icon};
use flux_base::motion::{self, Appear};
use flux_base::theme::{self, Theme, UiColors};

/// A chat lower than this keeps its room for the conversation: the reason is in the tooltip.
const LOW: f32 = 340.;

impl AgentChat {
    pub(in crate::ui::chat) fn render_foreign_text(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let ui = Theme::ui(cx);
        let why = why_blocked(&self.session.read(cx).blocked_call()?.source);
        let low = self.cards.chat_height(window) < LOW;
        let words = div()
            .id("claude-foreign-text-words")
            .flex_1()
            .min_w(px(200.))
            .flex()
            .flex_col()
            .child(
                div()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(ui.foreground)
                    .child(tr(
                        "There is text from outside in the chat: running is blocked",
                    )),
            )
            .map(|words| match low {
                true => words.tooltip(ui::tooltip(why, None)),
                false => words.child(div().text_color(ui.text_soft).child(why)),
            });
        let clean = ui::text_button("claude-clean-chat", tr("Open a Clean Chat"), false, ui)
            .flex_none()
            .tooltip(ui::tooltip(
                tr("A new chat with the same agent, model and mode; this one stays"),
                None,
            ))
            .on_click(cx.listener(|_, _: &ClickEvent, _, cx| {
                cx.stop_propagation();
                cx.emit(AgentChatEvent::OpenCleanChat);
            }));
        let close = ui::icon_button("claude-foreign-text-close", IconName::Close, ui)
            .flex_none()
            .tooltip(ui::tooltip(tr("Hide"), None))
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                cx.stop_propagation();
                let session = this.session.clone();
                session.update(cx, |session, cx| session.dismiss_blocked_call(cx));
            }));
        let banner = div()
            .w_full()
            .min_w_0()
            .flex()
            .items_start()
            .gap(px(10.))
            .px(px(14.))
            .py(px(8.))
            .bg(UiColors::tint(ui.warning, 0.1))
            .border_b_1()
            .border_color(UiColors::tint(ui.warning, 0.3))
            .text_size(px(theme::TEXT_SM))
            .line_height(px(18.))
            .child(
                div()
                    .flex_none()
                    .h(px(18.))
                    .flex()
                    .items_center()
                    .child(icon(IconName::Lock, ui.warning).size(px(14.))),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_x(px(12.))
                    .gap_y(px(6.))
                    .child(words)
                    .child(clean),
            )
            .child(close);
        Some(Appear::slide(0., -6.).curve(motion::SMOOTH).apply(
            "claude-foreign-text",
            div().flex_none().w_full().child(banner),
        ))
    }
}
