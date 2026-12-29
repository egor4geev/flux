use flux_agent::EntryId;
use flux_agent::session::UserEntry;
use gpui::prelude::*;
use gpui::{AnyElement, FontWeight, Hsla, Pixels, SharedString, div, px};

use crate::model::transcript::{
    MAIL_LINE_HEIGHT, MAIL_PREVIEW_LINES, MessageTone, mail_likely_exceeds_preview_lines,
    message_label_color, message_surface_colors, time_label,
};
use crate::ui::selection;
use crate::ui::transcript::{
    CARD_RADIUS, MailBody, Renderer, copy_icon, note_copied, small_button_frame,
};
use flux_base::components as ui;
use flux_base::i18n::tr;
use flux_base::icons::{IconName, icon};
use flux_base::markdown;
use flux_base::motion;
use flux_base::theme::{self, UiColors};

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

    /// Inter-agent mailbox message (subagent reply in a parent chat, or parent message in a
    /// subagent chat): beta 6 tinted surface, clear speaker label (never counted in the line cap),
    /// Markdown body collapsed to 10 visual lines with an Expand/Collapse toggle when longer.
    pub(in crate::ui::transcript) fn mail(
        &self,
        id: EntryId,
        user: &UserEntry,
        tone: MessageTone,
        body: &str,
    ) -> AnyElement {
        let ui = self.ui;
        let (bg, border) = message_surface_colors(tone, ui);
        let surface = Hsla { a: 1., ..ui.editor }.blend(bg);
        let label_color = message_label_color(tone, ui);
        let expanded = self.state.mail_is_expanded(id);
        let (collapsible, clip_height) = self.mail_fold_geometry(id, body, expanded);
        let group: SharedString = format!("claude-mail-{id}").into();
        let header = mail_header(tone, label_color);
        let body_element = self.mail_body(id, body, surface, expanded, collapsible, clip_height);
        let toggle =
            collapsible.then(|| self.mail_toggle_button(id, expanded, border, label_color));
        let footer = self.mail_footer(id, user, &group);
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
                    .flex()
                    .flex_col()
                    .px(px(14.))
                    .pt(px(8.))
                    .pb(px(if collapsible { 8. } else { 10. }))
                    .rounded(px(CARD_RADIUS))
                    .border_1()
                    .border_color(border)
                    .bg(bg)
                    .child(header)
                    .child(body_element)
                    .children(toggle),
            )
            .children(footer)
            .into_any_element()
    }

    fn mail_fold_geometry(
        &self,
        id: EntryId,
        body: &str,
        expanded: bool,
    ) -> (bool, Option<Pixels>) {
        let measured = self
            .state
            .mail_measure
            .borrow()
            .get(&id)
            .copied()
            .filter(|measure| measure.text_len == body.len());
        let collapsed_height = match measured {
            Some(measure) => measure.collapsed_height,
            None if mail_likely_exceeds_preview_lines(body, MAIL_PREVIEW_LINES) => {
                Some(px(MAIL_PREVIEW_LINES as f32 * MAIL_LINE_HEIGHT))
            }
            None => None,
        };
        let collapsible = collapsed_height.is_some();
        let clip_height = if expanded { None } else { collapsed_height };
        (collapsible, clip_height)
    }

    fn mail_body(
        &self,
        id: EntryId,
        body: &str,
        surface: Hsla,
        expanded: bool,
        collapsible: bool,
        clip_height: Option<Pixels>,
    ) -> AnyElement {
        let fallback;
        let blocks = match self.state.texts.get(&id) {
            Some(parsed) if parsed.len == body.len() => parsed.blocks.as_slice(),
            _ => {
                fallback = markdown::parse_with_breaks(body);
                fallback.as_slice()
            }
        };
        let select = self.select(id);
        let rendered = markdown::render_selectable_on(
            blocks,
            self.ui.foreground,
            self.theme,
            surface,
            format!("claude-mail-code-{id}"),
            self.marks(id).as_deref(),
            &select,
        );
        let clipped = div()
            .w_full()
            .min_w_0()
            .overflow_hidden()
            .line_height(px(MAIL_LINE_HEIGHT))
            .when_some(clip_height, |container, height| container.h(height))
            .cursor_text()
            .on_mouse_down(
                gpui::MouseButton::Left,
                selection::mouse_down(self.chat.clone(), id),
            )
            .child(div().w_full().min_w_0().child(rendered))
            .into_any_element();
        MailBody {
            element: clipped,
            chat: self.chat.clone(),
            entry_id: id,
            frame: self.state.frame.get(),
            text_len: body.len(),
            expanded,
            rendered_collapsible: collapsible,
            clip_height,
            drawn: self.state.drawn.clone(),
            measure: self.state.mail_measure.clone(),
            remeasured: self.state.mail_remeasured.clone(),
        }
        .into_any_element()
    }

    fn mail_toggle_button(
        &self,
        id: EntryId,
        expanded: bool,
        border: Hsla,
        label_color: Hsla,
    ) -> AnyElement {
        let ui = self.ui;
        let chat = self.chat.clone();
        let (glyph, label) = if expanded {
            (IconName::ChevronUp, tr("Show less"))
        } else {
            (IconName::ChevronDown, tr("Show more"))
        };
        div()
            .w_full()
            .mt(px(8.))
            .pt(px(6.))
            .border_t_1()
            .border_color(UiColors::tint(border, 0.7))
            .flex()
            .items_center()
            .child(
                div()
                    .id(("claude-mail-toggle", id))
                    .h(px(24.))
                    .px(px(8.))
                    .flex()
                    .items_center()
                    .gap(px(5.))
                    .rounded(px(ui::RADIUS_SM))
                    .text_size(px(theme::TEXT_XS))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(label_color)
                    .cursor_pointer()
                    .hover(move |style| style.bg(UiColors::tint(ui.foreground, 0.08)))
                    .active(motion::press)
                    .child(icon(glyph, label_color).size(px(12.)).flex_none())
                    .child(label)
                    .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, _, cx| {
                        cx.stop_propagation();
                        chat.update(cx, |chat, cx| {
                            chat.shown_transcript_mut().toggle_mail_expanded(id);
                            cx.notify();
                        })
                        .ok();
                    }),
            )
            .into_any_element()
    }

    fn mail_footer(
        &self,
        id: EntryId,
        user: &UserEntry,
        group: &SharedString,
    ) -> Option<AnyElement> {
        let ui = self.ui;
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
        (actions.is_some() || status.is_some()).then(|| {
            div()
                .h(px(20.))
                .flex()
                .items_center()
                .gap(px(6.))
                .text_size(px(theme::TEXT_XS))
                .text_color(ui.dim)
                .children(status)
                .children(actions)
                .into_any_element()
        })
    }
}

fn mail_header(tone: MessageTone, label_color: Hsla) -> AnyElement {
    let label = match tone {
        MessageTone::SubagentReply => tr("Subagent reply"),
        MessageTone::ParentTask => tr("Message from parent"),
        MessageTone::User => "",
    };
    div()
        .w_full()
        .min_w_0()
        .pb(px(6.))
        .flex()
        .items_center()
        .gap(px(6.))
        .text_size(px(theme::TEXT_XS))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(label_color)
        .child(
            icon(IconName::CornerDownRight, label_color)
                .size(px(12.))
                .flex_none(),
        )
        .child(div().min_w_0().truncate().child(label))
        .into_any_element()
}
