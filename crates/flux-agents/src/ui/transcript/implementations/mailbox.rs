use flux_agent::EntryId;
use flux_agent::session::{AgentSender, UserEntry};
use gpui::prelude::*;
use gpui::{AnyElement, FontWeight, div, px};

use crate::model::transcript::time_label;
use crate::ui::selection;
use crate::ui::transcript::{CARD_RADIUS, Renderer};
use flux_base::i18n::tr;
use flux_base::icons::{IconName, icon};
use flux_base::theme;

/// The time of a message, or that it waits or won't go.
pub(in crate::ui::transcript) fn message_status(user: &UserEntry) -> Option<String> {
    match (user.cancelled, user.queued) {
        (true, _) => Some(tr("Cancelled").to_owned()),
        (_, true) => Some(tr("Queued").to_owned()),
        _ => user.at.map(time_label),
    }
}

impl Renderer<'_> {
    /// What another agent wrote to this one: a card across the conversation, unlike the user's
    /// own messages — who wrote, then the text.
    pub(in crate::ui::transcript) fn mail(
        &self,
        id: EntryId,
        user: &UserEntry,
        sender: &AgentSender,
    ) -> AnyElement {
        let ui = self.ui;
        let (caption, name) = match sender {
            AgentSender::Parent(name) => (tr("From parent agent"), name.trim()),
            AgentSender::Subagent(name) => (tr("Reply from a subagent"), name.trim()),
        };
        let caption = match name.is_empty() {
            true => caption.to_string(),
            false => format!("{caption} · {name}"),
        };
        let status = message_status(user).map(|status| {
            div()
                .flex_none()
                .text_size(px(theme::TEXT_XS))
                .text_color(ui.text_muted)
                .child(status)
        });
        div()
            .w_full()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(4.))
            .px(px(12.))
            .py(px(9.))
            .rounded(px(CARD_RADIUS))
            .border_1()
            .border_color(ui.divider)
            .bg(ui.input_background)
            .when(user.queued || user.cancelled, |card| card.opacity(0.65))
            .child(
                div()
                    .w_full()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(icon(IconName::CornerDownRight, ui.text_muted).size(px(14.)))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_size(px(theme::TEXT_MD))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(ui.foreground)
                            .child(caption),
                    )
                    .children(status),
            )
            .child(
                div()
                    .w_full()
                    .min_w_0()
                    .pl(px(22.))
                    .cursor_text()
                    .on_mouse_down(
                        gpui::MouseButton::Left,
                        selection::mouse_down(self.chat.clone(), id),
                    )
                    .child(self.user_text(id, user.text.trim(), user.cancelled)),
            )
            .into_any_element()
    }
}
