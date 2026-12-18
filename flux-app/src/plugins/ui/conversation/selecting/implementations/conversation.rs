use flux_plugin::api::events::UiEvent;
use gpui::prelude::*;
use gpui::{
    AnyElement, ClickEvent, ClipboardItem, Context, FontWeight, MouseButton, MouseDownEvent,
    SharedString, Window, div, px,
};

use crate::base::components as ui;
use crate::base::icons::{IconName, icon};
use crate::base::theme::{self, UiColors};
use crate::i18n::{tr, trf};
use crate::plugins::ui::conversation::selecting::{Selecting, copied_text, selectable};
use crate::plugins::ui::conversation::view::{
    COLUMN_PADDING, COLUMN_WIDTH, Conversation, local_seconds, message_text,
};

/// Room for the circle at a row's left edge while selecting: the circle and the gap after it.
pub(in crate::plugins::ui::conversation) const CHECK_SPACE: f32 = 30.;

const CHECK_SIZE: f32 = 20.;

/// The selection's bar: as tall as the field with one line.
const BAR_HEIGHT: f32 = 46.;

impl Conversation {
    /// The message menu's "Select": selecting starts with the message; the keyboard goes to the
    /// feed (Esc, ⌘A).
    pub(in crate::plugins::ui::conversation) fn start_selecting(
        &mut self,
        message: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.spec.selection_actions.is_empty() {
            return;
        }
        let mut selecting = Selecting::default();
        selecting.click(message, false, &self.order, &self.messages);
        if selecting.chosen.is_empty() {
            return;
        }
        self.selecting = Some(selecting);
        self.selection = None;
        self.remeasure_all();
        window.focus(&self.focus_handle);
        cx.notify();
    }

    /// Selecting ends: the rows lose their circles, the field comes back with the keyboard.
    pub(in crate::plugins::ui::conversation) fn end_selecting(&mut self, cx: &mut Context<Self>) {
        if self.leave_selecting(cx) {
            self.take_keyboard = true;
        }
    }

    /// Selecting ends, the keyboard where it is: an action's picker or question takes it.
    fn leave_selecting(&mut self, cx: &mut Context<Self>) -> bool {
        if self.selecting.take().is_none() {
            return false;
        }
        self.remeasure_all();
        cx.notify();
        true
    }

    /// A click on a row while selecting; clearing the last selected message ends it.
    fn click_selecting(&mut self, id: &str, shift: bool, cx: &mut Context<Self>) {
        let Some(selecting) = self.selecting.as_mut() else {
            return;
        };
        selecting.click(id, shift, &self.order, &self.messages);
        if selecting.chosen.is_empty() {
            self.end_selecting(cx);
        }
        cx.notify();
    }

    /// ⌘A while selecting: every loaded message; otherwise the key goes on.
    pub(in crate::plugins::ui::conversation) fn select_all_messages(
        &mut self,
        _: &crate::plugins::ui::conversation::view::SelectAllMessages,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match self.selecting.as_mut() {
            Some(selecting) => {
                selecting.all(&self.order, &self.messages);
                cx.notify();
            }
            None => cx.propagate(),
        }
    }

    /// An action of the bar: the plugin gets the messages, and selecting ends.
    fn choose_selection_action(&mut self, action: String, cx: &mut Context<Self>) {
        let Some(selecting) = self.selecting.as_ref() else {
            return;
        };
        let messages = selecting.in_order(&self.order);
        self.leave_selecting(cx);
        self.emit(UiEvent::SelectionAction((action, messages)), cx);
    }

    /// The bar's Copy: the selected messages' texts, each under its author and time.
    fn copy_selected(&mut self, cx: &mut Context<Self>) {
        let Some(selecting) = self.selecting.as_ref() else {
            return;
        };
        let messages: Vec<(String, i64, String)> = selecting
            .in_order(&self.order)
            .iter()
            .filter_map(|id| self.messages.get(id))
            .map(|message| {
                let author = match (&message.author, message.outgoing) {
                    (Some(author), _) => author.name.clone(),
                    (None, true) => tr("You").to_string(),
                    (None, false) => self
                        .title
                        .as_ref()
                        .map(|t| t.to_string())
                        .unwrap_or_default(),
                };
                (author, local_seconds(message.date), message_text(message))
            })
            .collect();
        cx.write_to_clipboard(ClipboardItem::new_string(copied_text(&messages)));
        self.end_selecting(cx);
    }

    /// A message's row while selecting: the circle at its left edge, the message beside it (in
    /// `column` less the circle's room) `top` under the row's top, the tint across the feed when
    /// it is selected, and the cover that takes its clicks.
    pub(in crate::plugins::ui::conversation) fn render_selectable_row(
        &self,
        id: &str,
        column: f32,
        top: f32,
        body: AnyElement,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let chosen = self.selecting.as_ref().is_some_and(|s| s.has(id));
        let can = self.messages.get(id).is_some_and(selectable);
        let circle = div()
            .flex_none()
            .size(px(CHECK_SIZE))
            .mb(px(3.))
            .rounded_full()
            .flex()
            .items_center()
            .justify_center()
            .map(|circle| match (can, chosen) {
                (false, _) => circle,
                (true, true) => circle
                    .bg(ui.accent)
                    .child(icon(IconName::Check, ui.on_accent).size(px(12.))),
                (true, false) => circle
                    .border_1()
                    .border_color(UiColors::tint(ui.foreground, 0.35)),
            });
        let id = id.to_string();
        div()
            .id(SharedString::from(format!("fg-select-{id}")))
            .relative()
            .w_full()
            .flex()
            .justify_center()
            .pt(px(top))
            .when(chosen, |row| row.bg(UiColors::tint(ui.accent, 0.12)))
            .child(
                div()
                    .w(px(column))
                    .flex()
                    .items_end()
                    .child(div().flex_none().w(px(CHECK_SPACE)).child(circle))
                    .child(body),
            )
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .block_mouse_except_scroll()
                    .when(can, |cover| cover.cursor_pointer())
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                            cx.stop_propagation();
                            window.focus(&this.focus_handle);
                            this.click_selecting(&id, event.modifiers.shift, cx)
                        }),
                    ),
            )
            .into_any_element()
    }

    /// The bar in place of the field while selecting: "Selected: 3", the plugin's actions, Copy,
    /// ×.
    pub(in crate::plugins::ui::conversation) fn render_selection_bar(
        &self,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let count = self
            .selecting
            .as_ref()
            .map_or(0, |selecting| selecting.chosen.len());
        let actions = self.spec.selection_actions.iter().map(|action| {
            let label = action.label.clone().unwrap_or_else(|| action.id.clone());
            let element_id = SharedString::from(format!("fg-selection-{}", action.id));
            let button = if action.primary {
                ui::primary_button(element_id, label, true, ui)
            } else {
                ui::text_button(element_id, label, false, ui)
            };
            let action = action.id.clone();
            button.on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.choose_selection_action(action.clone(), cx)
            }))
        });
        div()
            .w_full()
            .flex()
            .justify_center()
            .px(px(COLUMN_PADDING))
            .pb(px(12.))
            .pt(px(6.))
            .child(
                div()
                    .id("fg-selection-bar")
                    .w_full()
                    .max_w(px(COLUMN_WIDTH))
                    .h(px(BAR_HEIGHT))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .pl(px(14.))
                    .pr(px(8.))
                    .rounded(px(11.))
                    .bg(ui.input_background)
                    .border_1()
                    .border_color(ui.input_border)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_size(px(theme::TEXT_SM))
                            .font_weight(FontWeight::MEDIUM)
                            .child(trf("Selected: {0}", &[&count])),
                    )
                    .children(actions)
                    .child(
                        ui::text_button("fg-selection-copy", tr("Copy"), false, ui).on_click(
                            cx.listener(|this, _: &ClickEvent, _, cx| this.copy_selected(cx)),
                        ),
                    )
                    .child(
                        ui::icon_button("fg-selection-close", IconName::Close, ui)
                            .tooltip(ui::tooltip(tr("Cancel"), Some("Esc".into())))
                            .on_click(
                                cx.listener(|this, _: &ClickEvent, _, cx| this.end_selecting(cx)),
                            ),
                    ),
            )
            .into_any_element()
    }
}
