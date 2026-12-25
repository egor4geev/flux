use flux_plugin::api::events::UiEvent;
use flux_plugin::api::ui::{ComposerSpec, RowAction};
use gpui::prelude::*;
use gpui::{
    AnyElement, ClickEvent, Context, ExternalPaths, Focusable, MouseButton, MouseDownEvent,
    ObjectFit, SharedString, Window, div, img, px,
};

use crate::base::icons::{IconName, icon, plugin_icon};
use crate::base::prompt_input::{self};
use crate::base::theme::{self, Theme, UiColors};
use crate::base::{components as ui, motion};
use crate::i18n::tr;
use crate::model::conversation::markup;
use crate::model::conversation::view::{Mark, is_picture};
use crate::ui::conversation::view::{
    CHIP_THUMBNAIL, COLUMN_PADDING, COLUMN_WIDTH, Conversation, FIELD_CONTEXT, FormatBold,
    FormatItalic, FormatMonospace, FormatSpoiler, FormatStrikethrough, Send, field_bar,
    quote_lines,
};
use crate::ui::conversation::{keyboard, panel};

/// Narrower than this, the field's buttons keep only their icons.
const NARROW_FIELD: f32 = 400.;

/// Send, a circle.
const SEND: f32 = 30.;

/// The field's inset from the feed's edges: its text stands on the feed's column.
pub(in crate::ui::conversation) const FIELD_INSET: f32 = COLUMN_PADDING - 10.;

/// How far the field, and what stands over it, keeps from the edges of a narrow conversation.
pub(in crate::ui::conversation) const FIELD_EDGE: f32 = 10.;

impl Conversation {
    /// The message field: the strip of what is answered or edited, the files, the text, the row of
    /// buttons under it.
    pub(in crate::ui::conversation::view) fn render_composer(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let composer = self.spec.composer.as_ref()?;
        let ui = Theme::ui(cx);
        let focused = self.input.focus_handle(cx).is_focused(window);
        let attachments = composer.attachments && self.editing.is_none();
        let field = div()
            .id("fg-composer")
            .key_context(FIELD_CONTEXT)
            .w_full()
            .max_w(px(COLUMN_WIDTH - 2. * FIELD_INSET))
            .flex()
            .flex_col()
            .gap(px(4.))
            .px(px(10.))
            .py(px(8.))
            .rounded(px(14.))
            .bg(ui.input_background)
            .border_1()
            .border_color(ui.input_border)
            .when(attachments, |field| {
                field
                    .drag_over::<ExternalPaths>(move |style, _, _, _| {
                        style.border_color(ui.focus_border).bg(ui.drop_target)
                    })
                    .on_drop(cx.listener(|this, paths: &ExternalPaths, _, cx| {
                        this.attach(paths.paths().to_vec(), cx)
                    }))
            })
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|this, event: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    this.open_field_menu(event.position, window, cx)
                }),
            )
            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                window.focus(&this.input.focus_handle(cx))
            }))
            .children(self.render_strip(ui, cx))
            .children(self.render_attached(ui, window, cx))
            .child(
                div()
                    .w_full()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .px(px(6.))
                    .py(px(6.))
                    .child(self.input.clone()),
            )
            .child(self.render_field_buttons(composer, attachments, ui, window, cx));
        let field = Self::field_actions(field, cx);
        let field_bounds = self.field_bounds.clone();
        Some(
            div()
                .on_children_prepainted(move |children, _, _| {
                    field_bounds.set(children.first().copied())
                })
                .w_full()
                .flex_none()
                .flex()
                .justify_center()
                .px(px(FIELD_EDGE))
                .pb(px(12.))
                .pt(px(4.))
                .child(ui::focus_field(field, "fg-composer-ring", focused, ui))
                // The suggestions over the field (part 5).
                .children(self.render_suggestions(window, cx))
                // The panel over the feed (part 4): outside the field's keys — ↵ in its search
                // isn't Send.
                .children(self.render_panel(window, cx))
                .into_any_element(),
        )
    }

    /// The field's keys.
    fn field_actions(
        field: gpui::Stateful<gpui::Div>,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        field
            .on_action(cx.listener(Self::send))
            // Esc closes the field's panel first, then leaves an edit.
            .capture_action(cx.listener(panel::field_escape))
            .on_action(cx.listener(Self::cancel_edit))
            .on_action(cx.listener(|this, _: &FormatBold, _, cx| this.format(Mark::Bold, cx)))
            .on_action(cx.listener(|this, _: &FormatItalic, _, cx| this.format(Mark::Italic, cx)))
            .on_action(cx.listener(|this, _: &FormatStrikethrough, _, cx| {
                this.format(Mark::Strikethrough, cx)
            }))
            .on_action(cx.listener(|this, _: &FormatSpoiler, _, cx| this.format(Mark::Spoiler, cx)))
            .on_action(
                cx.listener(|this, _: &FormatMonospace, _, cx| this.format(Mark::Monospace, cx)),
            )
            .on_action(cx.listener(Self::format_link))
            .on_action(cx.listener(Self::show_field_menu))
            // The suggestions' list (part 5) while it shows.
            .on_action(
                cx.listener(|this, _: &prompt_input::MenuNext, _, cx| this.move_suggestion(1, cx)),
            )
            .on_action(cx.listener(|this, _: &prompt_input::MenuPrevious, _, cx| {
                this.move_suggestion(-1, cx)
            }))
            .on_action(
                cx.listener(|this, _: &prompt_input::MenuAccept, window, cx| {
                    this.accept_suggestion(None, window, cx)
                }),
            )
            .on_action(cx.listener(|this, _: &prompt_input::MenuDismiss, _, cx| {
                this.dismiss_suggestions(cx)
            }))
    }

    /// Over the field: the message being edited, the quote being answered, or the messages to
    /// forward (part 5).
    fn render_strip(&self, ui: UiColors, cx: &mut Context<Self>) -> Option<gpui::Div> {
        if let Some(edit) = &self.editing {
            // As the field shows it: the formatting's marks left out.
            let text = match self.formatting() {
                true => markup::shown(&edit.text),
                false => edit.text.clone(),
            };
            let close = strip_close("fg-edit-cancel", ui).on_click(cx.listener(
                |this, _: &ClickEvent, _, cx| {
                    this.leave_editing(cx);
                    this.emit(UiEvent::EditCancelled, cx);
                },
            ));
            let lines = quote_lines(tr("Edit Message").into(), &text, ui);
            return Some(field_bar(IconName::Pencil, lines, close, ui));
        }
        if let Some(quote) = &self.reply_to {
            let close = strip_close("fg-reply-cancel", ui).on_click(cx.listener(
                |this, _: &ClickEvent, _, cx| {
                    this.reply_to = None;
                    this.emit(UiEvent::ReplyCancelled, cx);
                    cx.notify();
                },
            ));
            let lines = quote_lines(quote.author.clone().into(), &quote.text, ui);
            return Some(field_bar(IconName::CornerDownRight, lines, close, ui));
        }
        let forward = self.forwarding.as_ref()?;
        let close = strip_close("fg-forward-cancel", ui).on_click(cx.listener(
            |this, _: &ClickEvent, _, cx| {
                this.forwarding = None;
                this.emit(UiEvent::ForwardCancelled, cx);
                cx.notify();
            },
        ));
        let lines = quote_lines(forward.author.clone().into(), &forward.text, ui);
        Some(field_bar(IconName::Forward, lines, close, ui))
    }

    /// The files to send, a chip each; a picture's shows its thumbnail, decoded off the window's
    /// thread.
    fn render_attached(
        &self,
        ui: UiColors,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if self.attachments.is_empty() || self.editing.is_some() {
            return None;
        }
        let thumbnail_side = (CHIP_THUMBNAIL * window.scale_factor()).ceil() as u32;
        let chips = self.attachments.iter().enumerate().map(|(index, path)| {
            let name = path
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default();
            let thumbnail = is_picture(path)
                .then(|| {
                    crate::images::file(path, thumbnail_side, thumbnail_side, cx.entity_id(), cx)
                })
                .flatten();
            let shows_thumbnail = thumbnail.is_some();
            let glyph = match thumbnail {
                Some(image) => img(image)
                    .flex_none()
                    .size(px(CHIP_THUMBNAIL))
                    .rounded(px(ui::RADIUS_XS))
                    .object_fit(ObjectFit::Cover)
                    .into_any_element(),
                None => crate::base::icons::file_icon(&name, &ui)
                    .render()
                    .into_any_element(),
            };
            div()
                .flex()
                .items_center()
                .gap(px(6.))
                .h(px(24.))
                .pl(px(if shows_thumbnail { 3. } else { 8. }))
                .pr(px(4.))
                .rounded(px(ui::RADIUS_SM))
                .bg(UiColors::tint(ui.foreground, 0.05))
                .border_1()
                .border_color(ui.divider)
                .text_size(px(theme::TEXT_SM))
                .child(glyph)
                .child(div().max_w(px(220.)).truncate().child(name))
                .child(
                    ui::icon_button(("fg-chip-remove", index), IconName::Close, ui).on_click(
                        cx.listener(move |this, _: &ClickEvent, _, cx| {
                            if index < this.attachments.len() {
                                this.attachments.remove(index);
                            }
                            cx.notify();
                        }),
                    ),
                )
        });
        Some(
            div()
                .flex()
                .flex_wrap()
                .gap(px(6.))
                .children(chips)
                .into_any_element(),
        )
    }

    /// The row under the text: the plugin's buttons, 📎, ☺, a bot's ⌨; at the right the plugin's
    /// button with a choice and Send.
    fn render_field_buttons(
        &self,
        composer: &ComposerSpec,
        attachments: bool,
        ui: UiColors,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let narrow = (self.field_bounds.get())
            .is_some_and(|field| f32::from(field.size.width) < NARROW_FIELD);
        let of = |choice: bool| composer.actions.iter().filter(move |a| a.primary == choice);
        let actions: Vec<_> = of(false)
            .map(|action| self.render_field_action(action, false, ui, cx))
            .collect();
        let choices: Vec<_> = of(true)
            .map(|action| self.render_field_action(action, narrow, ui, cx))
            .collect();
        // The ☺ button of the field's panel (part 4), with the panel while it is open.
        let panel_button = (!composer.panel.is_empty())
            .then(|| self.render_panel_button(&composer.panel, window, cx));
        let attach = attachments.then(|| {
            ui::icon_button("fg-attach", IconName::Paperclip, ui)
                .tooltip(ui::tooltip(tr("Attach Files"), None))
                .on_click(
                    cx.listener(|this, _: &ClickEvent, window, cx| this.choose_files(window, cx)),
                )
        });
        div()
            .w_full()
            .min_w_0()
            .flex()
            .items_center()
            .gap(px(3.))
            .children(actions)
            .children(attach)
            .children(panel_button)
            .children(self.render_keyboard_button(ui, cx))
            .child(div().flex_1())
            .children(choices)
            .child(self.render_send(ui, cx))
            .into_any_element()
    }

    /// The ⌨ of a bot's keyboard (part 5): shows and hides it.
    fn render_keyboard_button(&self, ui: UiColors, cx: &mut Context<Self>) -> Option<AnyElement> {
        let open = self.keyboard_open;
        if !keyboard::reply_keyboard_shows(self.reply_keyboard.as_ref(), open).1 {
            return None;
        }
        let tooltip = match open {
            true => tr("Hide the Bot's Keyboard"),
            false => tr("Show the Bot's Keyboard"),
        };
        Some(
            ui::toggle_button("fg-keyboard", IconName::Keyboard, open, ui)
                .tooltip(ui::tooltip(tooltip, None))
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.keyboard_open = !this.keyboard_open;
                    cx.notify();
                }))
                .into_any_element(),
        )
    }

    /// A plugin's button by the field; one with a choice behind it (`primary`) ends with ⌄.
    /// `narrow` — its icon alone, the label in the tooltip.
    fn render_field_action(
        &self,
        action: &RowAction,
        narrow: bool,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let label = action.label.clone().unwrap_or_default();
        let glyph = action
            .icon
            .as_deref()
            .and_then(|name| plugin_icon(&self.plugin, name, &ui));
        let only_icon = narrow && glyph.is_some();
        let tooltip = match only_icon {
            true => Some(label.clone()),
            false => action.tooltip.clone(),
        };
        let id = action.id.clone();
        let bounds = action.primary.then(|| self.action_bounds.clone());
        let button = div()
            .id(SharedString::from(format!("fg-composer-{id}")))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(6.))
            .h(px(SEND))
            .px(px(8.))
            .rounded(px(ui::RADIUS_SM))
            .text_size(px(12.5))
            .text_color(ui.text_soft)
            .cursor_pointer()
            .hover(move |style| style.bg(ui.hover))
            .children(glyph.map(|glyph| glyph.render(ui.text_soft)))
            .when(!only_icon, |button| button.child(label))
            .when(action.primary, |button| {
                button.child(icon(IconName::ChevronDown, ui.text_muted).size(px(11.)))
            })
            .when_some(tooltip, |button, tooltip| {
                button.tooltip(ui::tooltip(tooltip, None))
            })
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                let composed = this.composed(cx);
                this.emit(UiEvent::ComposerAction((id.clone(), composed)), cx)
            }));
        div()
            .flex_none()
            .when_some(bounds, |place, bounds| {
                place.on_children_prepainted(move |children, _, _| {
                    bounds.set(children.first().copied())
                })
            })
            .child(button)
            .into_any_element()
    }

    /// Send: an accent circle, gray while there is nothing to send; a tick while editing. The
    /// right button opens the other ways to send (part 5).
    fn render_send(&self, ui: UiColors, cx: &mut Context<Self>) -> AnyElement {
        let editing = self.editing.is_some();
        let ready = !self.input.read(cx).text().trim().is_empty()
            || (!editing && !self.attachments.is_empty())
            || self.forwarding.is_some();
        let (fill, glyph) = match ready {
            true => (ui.accent, ui.accent_label()),
            false => (UiColors::tint(ui.foreground, 0.08), ui.text_muted),
        };
        let options = (self.spec.composer.as_ref())
            .is_some_and(|composer| !composer.send_options.is_empty() && !editing);
        let tooltip = match (editing, options) {
            (true, _) => tr("Save"),
            (false, true) => tr("Send · Right-Click for Options"),
            (false, false) => tr("Send"),
        };
        let send_bounds = self.send_bounds.clone();
        let button = div()
            .id("fg-send")
            .flex_none()
            .size(px(SEND))
            .rounded_full()
            .bg(fill)
            .flex()
            .items_center()
            .justify_center()
            .when(ready, |button| {
                button
                    .cursor_pointer()
                    .hover(|style| style.opacity(0.88))
                    .active(motion::press)
            })
            .child(
                icon(
                    match editing {
                        true => IconName::Check,
                        false => IconName::ArrowUp,
                    },
                    glyph,
                )
                .size(px(16.)),
            )
            // Not over Send's own menu (part 5).
            .when(self.menu.is_none(), |button| {
                button.tooltip(ui::tooltip(tooltip, None))
            })
            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.send(&Send, window, cx)))
            // The other ways to send (part 5), not the field's menu.
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|this, event: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    this.open_send_menu(event.position, window, cx)
                }),
            );
        div()
            .pl(px(3.))
            .on_children_prepainted(move |children, _, _| {
                send_bounds.set(children.first().copied())
            })
            .child(button)
            .into_any_element()
    }
}

/// × at the end of the strip over the field.
fn strip_close(id: &'static str, ui: UiColors) -> gpui::Stateful<gpui::Div> {
    ui::icon_button(id, IconName::Close, ui).tooltip(ui::tooltip(tr("Cancel"), None))
}
