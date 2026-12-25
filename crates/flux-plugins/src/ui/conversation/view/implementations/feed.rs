//! The feed as a part of the conversation: its list with what floats over it, the window's card
//! under it.

use flux_plugin::api::ui::History;
use gpui::prelude::*;
use gpui::{
    AnyElement, ClickEvent, Context, Div, Focusable, KeyDownEvent, Stateful, WeakEntity, Window,
    div, list, px,
};

use crate::base::icons::{IconName, icon};
use crate::base::theme::UiColors;
use crate::ui::conversation::view::{
    COLUMN_WIDTH, Conversation, FIELD_EDGE, FIELD_INSET, drag_listener, loading_pill, window_active,
};

const CARD_RADIUS: f32 = 13.;

/// A longer card scrolls.
const CARD_HEIGHT: f32 = 300.;

impl Conversation {
    /// What the window draws between the feed and the field in this frame: an agent's question
    /// about the chat. The window's view is drawn before the conversation in every frame.
    pub(crate) fn set_over_field(&mut self, card: Vec<AnyElement>) {
        self.over_field = card;
    }

    pub(super) fn render_over_field(&mut self, ui: UiColors) -> Option<Div> {
        let blocks = std::mem::take(&mut self.over_field);
        if blocks.is_empty() || self.selecting.is_some() {
            return None;
        }
        let card = div()
            .id("fg-over-field")
            .w_full()
            .max_h(px(CARD_HEIGHT))
            .overflow_y_scroll()
            .px(px(13.))
            .py(px(11.))
            .flex()
            .flex_col()
            .gap(px(8.))
            .rounded(px(CARD_RADIUS))
            .bg(ui.island)
            .border_1()
            .border_color(UiColors::tint(ui.accent, 0.34))
            .children(blocks);
        Some(
            div()
                .flex_none()
                .w_full()
                .px(px(FIELD_EDGE))
                .pb(px(8.))
                .child(
                    div()
                        .w_full()
                        .max_w(px(COLUMN_WIDTH - 2. * FIELD_INSET))
                        .mx_auto()
                        .child(card),
                ),
        )
    }

    pub(super) fn render_feed(&self, ui: UiColors, cx: &mut Context<Self>) -> AnyElement {
        if self.order.is_empty() {
            return div()
                .flex_1()
                .min_h_0()
                .flex()
                .items_center()
                .justify_center()
                .text_color(ui.text_muted)
                .child(self.spec.empty_text.clone().unwrap_or_default())
                .into_any_element();
        }
        let sight = self.sight.clone();
        let weak: WeakEntity<Self> = cx.entity().downgrade();
        let loading = |history: History| history == History::Loading;
        div()
            .relative()
            .flex_1()
            .min_h_0()
            .child(
                list(
                    self.list.clone(),
                    cx.processor(|this, ix, window, cx| this.render_item(ix, window, cx)),
                )
                .size_full(),
            )
            .child(drag_listener(weak.clone()))
            // After the feed is laid out (its messages recorded where they were drawn): what
            // is on screen, and the ends in sight.
            .on_children_prepainted(move |children, window, cx| {
                {
                    let mut sight = sight.borrow_mut();
                    sight.viewport = children.first().copied();
                    sight.active = window_active(window);
                }
                weak.update(cx, |this, cx| this.observe_sight(cx)).ok();
            })
            .when(loading(self.older), |feed| {
                feed.child(loading_pill(ui).absolute().top(px(8.)))
            })
            .when(loading(self.newer), |feed| {
                feed.child(loading_pill(ui).absolute().bottom(px(8.)))
            })
            .when(!self.at_bottom, |feed| feed.child(to_bottom(ui, cx)))
            .into_any_element()
    }

    /// Typing while the feed has the keyboard (after a selection) goes on in the field.
    pub(super) fn type_on(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let keys = &event.keystroke;
        let Some(typed) = keys
            .key_char
            .clone()
            .filter(|text| !text.is_empty() && !text.chars().any(char::is_control))
        else {
            return;
        };
        if keys.modifiers.platform
            || keys.modifiers.control
            || keys.modifiers.function
            || self.spec.composer.is_none()
            || self.spec.field_button.is_some()
            || self.selecting.is_some()
            || !self.focus_handle.is_focused(window)
        {
            return;
        }
        self.selection = None;
        window.focus(&self.input.focus_handle(cx));
        self.input.update(cx, |input, cx| input.insert(&typed, cx));
        cx.stop_propagation();
        cx.notify();
    }
}

/// To the newest message, while it is out of sight.
fn to_bottom(ui: UiColors, cx: &mut Context<Conversation>) -> Stateful<Div> {
    div()
        .id("fg-to-bottom")
        .absolute()
        .right(px(16.))
        .bottom(px(12.))
        .size(px(34.))
        .rounded_full()
        .bg(ui.elevated)
        .border_1()
        .border_color(ui.elevated_border)
        .shadow_md()
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .child(icon(IconName::ArrowDown, ui.text_muted))
        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.scroll_to_bottom(cx)))
}
