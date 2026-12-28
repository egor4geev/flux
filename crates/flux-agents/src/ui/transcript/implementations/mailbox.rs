use flux_agent::EntryId;
use flux_agent::session::UserEntry;
use gpui::prelude::*;
use gpui::{AnyElement, SharedString, div, px};

use crate::model::transcript::{MessageTone, message_surface_colors, time_label};
use crate::ui::selection;
use crate::ui::transcript::{CARD_RADIUS, Renderer, copy_icon, note_copied, small_button_frame};
use flux_base::components as ui;
use flux_base::i18n::tr;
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
    /// Tinted bubble holding the user's own message text.
    pub(in crate::ui::transcript) fn user_bubble(
        &self,
        id: EntryId,
        text: &str,
        cancelled: bool,
        share: f32,
    ) -> gpui::Div {
        let (bg, border) = message_surface_colors(MessageTone::User, self.ui);
        div()
            .max_w(gpui::relative(share))
            .px(px(14.))
            .pt(px(8.))
            .pb(px(9.))
            .rounded(px(12.))
            .border_1()
            .border_color(border)
            .bg(bg)
            .cursor_text()
            .on_mouse_down(
                gpui::MouseButton::Left,
                selection::mouse_down(self.chat.clone(), id),
            )
            .child(self.user_text(id, text, cancelled))
    }

    /// What another agent wrote to this one: differentiated purely by its tinted background color
    /// relative to the user's messages and the lead agent's canvas, with no sender heading.
    pub(in crate::ui::transcript) fn mail(
        &self,
        id: EntryId,
        user: &UserEntry,
        tone: MessageTone,
        body: &str,
    ) -> AnyElement {
        let ui = self.ui;
        let (bg, border) = message_surface_colors(tone, ui);
        let group: SharedString = format!("claude-mail-{id}").into();
        let status = message_status(user);
        let actions = (!user.queued && !user.cancelled).then(|| {
            let copied = self.state.just_copied(id);
            let chat = self.chat.clone();
            let copy = small_button_frame(("claude-mail-copy", id), ui)
                .child(copy_icon(copied, 13., ui.text_muted, ui.text_muted))
                .tooltip(ui::tooltip(tr("Copy"), None))
                .on_click(move |_, _, cx| {
                    chat.update(cx, |chat, cx| {
                        chat.copy_message(id, cx);
                        note_copied(chat, id, cx);
                    })
                    .ok();
                });
            div()
                .id(("claude-mail-actions", id))
                .flex()
                .items_center()
                .when(!copied, |row| {
                    row.opacity(0.)
                        .group_hover(group.clone(), |style| style.opacity(1.))
                })
                .child(copy)
        });
        let footer = (actions.is_some() || status.is_some()).then(|| {
            div()
                .h(px(20.))
                .flex()
                .items_center()
                .gap(px(6.))
                .text_size(px(theme::TEXT_XS))
                .text_color(ui.dim)
                .children(status)
                .children(actions)
        });
        div()
            .group(group)
            .w_full()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(4.))
            .when(user.queued || user.cancelled, |col| col.opacity(0.65))
            .child(
                div()
                    .w_full()
                    .min_w_0()
                    .px(px(14.))
                    .pt(px(9.))
                    .pb(px(10.))
                    .rounded(px(CARD_RADIUS))
                    .border_1()
                    .border_color(border)
                    .bg(bg)
                    .cursor_text()
                    .on_mouse_down(
                        gpui::MouseButton::Left,
                        selection::mouse_down(self.chat.clone(), id),
                    )
                    .child(self.user_text(id, body, user.cancelled)),
            )
            .children(footer)
            .into_any_element()
    }
}
