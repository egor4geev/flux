use flux_plugin::api::events::UiEvent;
use flux_plugin::api::ui::{Composed, KeyboardButton, KeyboardKind, RowAction};
use gpui::prelude::*;
use gpui::{AnyElement, ClickEvent, Context, SharedString, div, px, relative};

use crate::base::icons::{IconName, icon, plugin_icon};
use crate::base::theme::{self, UiColors};
use crate::base::{components as ui, motion};
use crate::ui::conversation::keyboard::{
    BUTTON_HEIGHT, BUTTON_PADDING_X, GAP, reply_keyboard_shows, row_widths,
};
use crate::ui::conversation::view::{COLUMN_WIDTH, Conversation, FIELD_EDGE, FIELD_INSET};

/// The strip in place of the field.
const STRIP_HEIGHT: f32 = 50.;

/// The most of the conversation's height the bot's keyboard takes: taller, it scrolls.
const REPLY_MOST: f32 = 0.4;

impl Conversation {
    /// The message's buttons, `width` wide: a long text wraps.
    pub(in crate::ui::conversation) fn render_keyboard(
        &self,
        message: &str,
        rows: &[Vec<KeyboardButton>],
        width: f32,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        div()
            .w(px(width))
            .pb(px(2.))
            .flex()
            .flex_col()
            .gap(px(GAP))
            .children(rows.iter().enumerate().map(|(row_index, row)| {
                let widths = row_widths(row.len(), width);
                div()
                    .flex()
                    .gap(px(GAP))
                    .children(row.iter().zip(widths).map(|(button, button_width)| {
                        let mark = match button.kind {
                            KeyboardKind::Action => None,
                            KeyboardKind::Link => Some(IconName::ArrowUpRight),
                            KeyboardKind::Field => Some(IconName::CornerDownRight),
                        };
                        let (message, id) = (message.to_string(), button.id.clone());
                        let key = format!("fg-key-{message}-{row_index}-{id}");
                        bot_button(SharedString::from(key), button, ui)
                            .w(px(button_width))
                            .children(mark.map(|mark| {
                                div()
                                    .absolute()
                                    .top(px(3.))
                                    .right(px(4.))
                                    .child(icon(mark, ui.text_muted).size(px(10.)))
                            }))
                            // A press here isn't a selection of the feed's text.
                            .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| {
                                cx.stop_propagation()
                            })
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
    pub(in crate::ui::conversation) fn render_reply_keyboard(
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
                .px(px(FIELD_EDGE))
                .pt(px(6.))
                .child(
                    div()
                        .id("fg-reply-keyboard")
                        .w_full()
                        .max_w(px(COLUMN_WIDTH - 2. * FIELD_INSET))
                        .max_h_full()
                        .overflow_y_scroll()
                        .flex()
                        .flex_col()
                        .gap(px(GAP))
                        .children(rows.enumerate().map(|(row_index, row)| {
                            div().flex().gap(px(GAP)).children(row.iter().map(|button| {
                                let id = button.id.clone();
                                let key = format!("fg-reply-key-{row_index}-{id}");
                                bot_button(SharedString::from(key), button, ui)
                                    .flex_1()
                                    .min_w_0()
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

    /// The line in place of the field where the user can't write (`field-note`).
    pub(in crate::ui::conversation) fn render_field_note(
        &self,
        ui: UiColors,
    ) -> Option<AnyElement> {
        let note = self.spec.field_note.clone()?;
        Some(field_strip(ui).child(note).into_any_element())
    }

    /// The button in place of the field: the main one ("Join", "Start"), or a quiet one with its
    /// icon ("Mute").
    pub(in crate::ui::conversation) fn render_field_button(
        &self,
        button: &RowAction,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let id = button.id.clone();
        let key = SharedString::from(format!("fg-field-button-{id}"));
        let label = button.label.clone().unwrap_or_default();
        let glyph = button
            .icon
            .as_deref()
            .and_then(|name| plugin_icon(&self.plugin, name, &ui));
        let shown = match glyph {
            Some(glyph) => ui::quiet_button(key, "", ui)
                .flex()
                .items_center()
                .gap(px(7.))
                .child(glyph.render(ui.text_soft))
                .child(label),
            None => ui::primary_button(key, label, true, ui),
        };
        field_strip(ui)
            .child(
                shown.on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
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

/// The strip where the field would be: a line over it, what is in it in the middle.
fn field_strip(ui: UiColors) -> gpui::Div {
    div()
        .w_full()
        .flex_none()
        .min_h(px(STRIP_HEIGHT))
        .px(px(16.))
        .flex()
        .items_center()
        .justify_center()
        .border_t_1()
        .border_color(ui.divider)
        .text_size(px(theme::TEXT_SM))
        .text_color(ui.text_muted)
}

/// A button of a bot's: the accent's text on the feed's background.
fn bot_button(
    id: SharedString,
    button: &KeyboardButton,
    ui: UiColors,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .relative()
        .flex_none()
        .min_h(px(BUTTON_HEIGHT))
        .px(px(BUTTON_PADDING_X))
        .py(px(5.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(9.))
        .bg(ui.editor)
        .border_1()
        .border_color(ui.divider)
        .text_size(px(theme::TEXT_MD))
        .line_height(px(17.))
        .text_color(ui.accent_text)
        .cursor_pointer()
        .hover(move |style| style.bg(UiColors::tint(ui.accent, 0.12)))
        .active(move |style| motion::press(style.bg(ui.pressed)))
        .child(div().min_w_0().text_center().child(button.text.clone()))
}
