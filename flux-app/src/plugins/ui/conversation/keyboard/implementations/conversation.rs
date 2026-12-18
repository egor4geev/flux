use flux_plugin::api::events::UiEvent;
use flux_plugin::api::ui::{Composed, KeyboardButton, KeyboardKind, RowAction};
use gpui::prelude::*;
use gpui::{AnyElement, ClickEvent, Context, FontWeight, SharedString, div, px, relative};

use crate::base::icons::{IconName, icon};
use crate::base::theme::{self, UiColors};
use crate::base::{components as ui, motion};
use crate::plugins::ui::conversation::keyboard::{
    BUTTON_HEIGHT, BUTTON_PADDING_X, GAP, reply_keyboard_shows, row_widths,
};
use crate::plugins::ui::conversation::view::{COLUMN_PADDING, COLUMN_WIDTH, Conversation};

/// A button's height in a bot's keyboard over the field.
const REPLY_BUTTON_HEIGHT: f32 = 34.;

/// The most of the conversation's height the bot's keyboard takes: taller, it scrolls.
const REPLY_MOST: f32 = 0.4;

impl Conversation {
    /// The message's buttons, `width` wide (the bubble's).
    pub(in crate::plugins::ui::conversation) fn render_keyboard(
        &self,
        message: &str,
        rows: &[Vec<KeyboardButton>],
        width: f32,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        div()
            .w(px(width))
            .flex()
            .flex_col()
            .gap(px(GAP))
            .children(rows.iter().enumerate().map(|(row_index, row)| {
                let widths = row_widths(row.len(), width);
                div()
                    .flex()
                    .gap(px(GAP))
                    .children(row.iter().zip(widths).map(|(button, button_width)| {
                        let (message, id) = (message.to_string(), button.id.clone());
                        let mark = match button.kind {
                            KeyboardKind::Action => None,
                            KeyboardKind::Link => Some(IconName::ArrowUpRight),
                            KeyboardKind::Field => Some(IconName::CornerDownRight),
                        };
                        div()
                            .id(SharedString::from(format!(
                                "fg-key-{message}-{row_index}-{}",
                                button.id
                            )))
                            .relative()
                            .flex_none()
                            .w(px(button_width))
                            .h(px(BUTTON_HEIGHT))
                            .px(px(BUTTON_PADDING_X))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(px(ui::RADIUS_MD))
                            .bg(UiColors::tint(ui.foreground, 0.05))
                            .border_1()
                            .border_color(ui.input_border)
                            .text_size(px(theme::TEXT_SM))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(ui.foreground)
                            .cursor_pointer()
                            .hover(move |style| style.bg(ui.hover))
                            .active(move |style| motion::press(style.bg(ui.pressed)))
                            // A press here isn't a selection of the feed's text.
                            .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| {
                                cx.stop_propagation()
                            })
                            .child(div().min_w_0().truncate().child(button.text.clone()))
                            .children(mark.map(|mark| {
                                div()
                                    .absolute()
                                    .top(px(3.))
                                    .right(px(4.))
                                    .child(icon(mark, ui.text_muted).size(px(10.)))
                            }))
                            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                cx.stop_propagation();
                                this.emit(
                                    UiEvent::KeyboardPressed((message.clone(), id.clone())),
                                    cx,
                                )
                            }))
                    }))
            }))
            .into_any_element()
    }

    /// The bot's keyboard over the field (part 5), when it shows: its rows across the column,
    /// scrolling past two fifths of the conversation's height.
    pub(in crate::plugins::ui::conversation) fn render_reply_keyboard(
        &self,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let keyboard = self.reply_keyboard.as_ref();
        if !reply_keyboard_shows(keyboard, self.keyboard_open).0
            || self.spec.composer.is_none()
            || self.spec.field_button.is_some()
        {
            return None;
        }
        let rows = keyboard?.rows.iter().filter(|row| !row.is_empty());
        Some(
            div()
                .flex_none()
                .max_h(relative(REPLY_MOST))
                .w_full()
                .flex()
                .justify_center()
                .px(px(COLUMN_PADDING))
                .pt(px(6.))
                .child(
                    div()
                        .id("fg-reply-keyboard")
                        .w_full()
                        .max_w(px(COLUMN_WIDTH))
                        .max_h_full()
                        .overflow_y_scroll()
                        .flex()
                        .flex_col()
                        .gap(px(GAP))
                        .children(rows.enumerate().map(|(row_index, row)| {
                            div().flex().gap(px(GAP)).children(row.iter().map(|button| {
                                let id = button.id.clone();
                                div()
                                    .id(SharedString::from(format!(
                                        "fg-reply-key-{row_index}-{}",
                                        button.id
                                    )))
                                    .flex_1()
                                    .min_w_0()
                                    .h(px(REPLY_BUTTON_HEIGHT))
                                    .px(px(BUTTON_PADDING_X))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .rounded(px(ui::RADIUS_MD))
                                    .bg(UiColors::tint(ui.foreground, 0.05))
                                    .border_1()
                                    .border_color(ui.input_border)
                                    .text_size(px(theme::TEXT_SM))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(ui.foreground)
                                    .cursor_pointer()
                                    .hover(move |style| style.bg(ui.hover))
                                    .active(move |style| motion::press(style.bg(ui.pressed)))
                                    .child(div().min_w_0().truncate().child(button.text.clone()))
                                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                        this.emit(
                                            UiEvent::KeyboardPressed((String::new(), id.clone())),
                                            cx,
                                        )
                                    }))
                            }))
                        })),
                )
                .into_any_element(),
        )
    }

    /// The line in place of the field where the user can't write (`field-note`), as tall as the
    /// button in its place.
    pub(in crate::plugins::ui::conversation) fn render_field_note(
        &self,
        ui: UiColors,
    ) -> Option<AnyElement> {
        let note = self.spec.field_note.clone()?;
        Some(
            div()
                .w_full()
                .flex()
                .justify_center()
                .px(px(COLUMN_PADDING))
                .pb(px(12.))
                .pt(px(6.))
                .child(
                    div()
                        .w_full()
                        .max_w(px(COLUMN_WIDTH))
                        .h(px(40.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(theme::TEXT_SM))
                        .text_color(ui.text_muted)
                        .child(note),
                )
                .into_any_element(),
        )
    }

    /// The button in place of the field: its label in the accent, across the column.
    pub(in crate::plugins::ui::conversation) fn render_field_button(
        &self,
        button: &RowAction,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let id = button.id.clone();
        div()
            .w_full()
            .flex()
            .justify_center()
            .px(px(COLUMN_PADDING))
            .pb(px(12.))
            .pt(px(6.))
            .child(
                div()
                    .id(SharedString::from(format!("fg-field-button-{}", button.id)))
                    .w_full()
                    .max_w(px(COLUMN_WIDTH))
                    .h(px(40.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(11.))
                    .bg(ui.input_background)
                    .border_1()
                    .border_color(ui.input_border)
                    .text_size(px(theme::TEXT_MD))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(ui.accent_text)
                    .cursor_pointer()
                    .hover(move |style| style.bg(ui.hover))
                    .active(move |style| motion::press(style.bg(ui.pressed)))
                    .child(button.label.clone().unwrap_or_default())
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        let composed = Composed {
                            text: String::new(),
                            files: Vec::new(),
                            reply_to: None,
                        };
                        this.emit(UiEvent::ComposerAction((id.clone(), composed)), cx)
                    })),
            )
            .into_any_element()
    }
}
