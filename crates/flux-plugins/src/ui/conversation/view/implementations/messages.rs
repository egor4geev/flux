use flux_plugin::api::events::UiEvent;
use flux_plugin::api::ui::{Delivery, Message};
use gpui::prelude::*;
use gpui::{
    AnyElement, ClickEvent, Context, FontWeight, Hsla, MouseButton, MouseDownEvent, SharedString,
    Window, div, px,
};

use crate::base::components as ui;
use crate::base::icons::{IconName, icon, plugin_icon};
use crate::base::theme::{self, UiColors};
use crate::i18n::{tr, trf};
use crate::model::conversation::view::{offers, sticker_only};
use crate::ui::conversation::view::{
    AVATAR_GAP, AVATAR_SIZE, BUBBLE_MIN_WIDTH, BUBBLE_PADDING_BOTTOM, BUBBLE_PADDING_TOP,
    BUBBLE_PADDING_X, BUBBLE_RADIUS, BUBBLE_SHARE, BUBBLE_WIDTH, Conversation, LINE_HEIGHT, Look,
    META_HEIGHT, NARROW_COLUMN, NARROW_SHARE, TAIL_RADIUS, foot_width, natural_width,
    render_avatar, render_meta,
};

/// A button beside a bubble.
const TOOL: f32 = 26.;

/// The room of the buttons beside a message: three of them.
const TOOLS_WIDTH: f32 = 3. * TOOL + 2.;

/// A message alone in its place: no line of the author's own.
const SPEAKER_SIZE: f32 = 12.5;

/// The longest side a message's buttons take: this share of the column, and no more than this.
const KEYBOARD_WIDTH: f32 = 420.;

impl Conversation {
    /// A message in its place: the author's picture, the bubble with the buttons under it, the
    /// buttons beside it.
    pub(in crate::ui::conversation::view) fn render_message(
        &self,
        message: &Message,
        look: &Look,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ui = look.ui;
        let avatar = match (
            &message.author,
            message.outgoing || message.sponsored.is_some(),
        ) {
            (Some(author), false) => author.avatar.clone(),
            _ => None,
        };
        let column = match avatar.is_some() {
            true => look.column - AVATAR_SIZE - AVATAR_GAP,
            false => look.column,
        };
        let share = match column < NARROW_COLUMN {
            true => NARROW_SHARE,
            false => BUBBLE_SHARE,
        };
        // The hovered message's buttons keep their place beside the bubble: what is in it is sized
        // to the width it really gets.
        let widest = (column * share)
            .min(column - TOOLS_WIDTH - AVATAR_GAP)
            .clamp(BUBBLE_MIN_WIDTH, BUBBLE_WIDTH);
        let bubble = self.render_bubble(message, look, widest - 2. * BUBBLE_PADDING_X, window, cx);
        // An advertisement has its button in the bubble.
        let keyboard = (!message.keyboard.is_empty() && message.sponsored.is_none()).then(|| {
            let width = widest.min(KEYBOARD_WIDTH);
            self.render_keyboard(&message.id, &message.keyboard, width, ui, cx)
        });
        let bubble = match keyboard {
            None => bubble,
            Some(keyboard) => div()
                .flex()
                .flex_col()
                .gap(px(6.))
                .when(message.outgoing, |column| column.items_end())
                .child(bubble)
                .child(keyboard)
                .into_any_element(),
        };
        // Not while selecting messages (part 5): a click selects.
        let tools = (self.selecting.is_none() && message.sponsored.is_none())
            .then(|| self.render_tools(message, ui, cx));
        let row = div()
            .w_full()
            .flex()
            .items_start()
            .gap(px(AVATAR_GAP))
            .group("fg-message");
        if message.outgoing {
            return row
                .justify_end()
                .children(tools)
                .child(bubble)
                .into_any_element();
        }
        // Beside the first message of a run; the others keep its place.
        let avatar = avatar.map(|avatar| match look.first_of_run {
            true => render_avatar(
                &avatar,
                AVATAR_SIZE,
                &self.plugin,
                cx.entity_id(),
                window,
                cx,
            ),
            false => div().flex_none().w(px(AVATAR_SIZE)),
        });
        row.children(avatar)
            .child(bubble)
            .children(tools)
            .into_any_element()
    }

    /// The bubble: what is in it, the reactions and the time at its foot. A sticker or a round
    /// video goes without one.
    fn render_bubble(
        &self,
        message: &Message,
        look: &Look,
        inner: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ui = look.ui;
        let bare = sticker_only(message);
        let mut content = match message.sponsored.is_some() {
            true => self.render_ad_head(message, ui, cx),
            false => self.render_heading(message, look, bare, cx),
        };
        let (parts, transcript_button) = self.render_parts(message, look, inner, window, cx);
        content.extend(parts);
        content.extend(self.render_transcript(&message.id, bare, !transcript_button, look, cx));
        if message.sponsored.is_some() {
            content.extend(self.render_ad_buttons(message, ui, cx));
        } else {
            content.push(self.render_foot(message, inner, ui, window, cx));
        }
        let (menu_id, select_id) = (message.id.clone(), message.id.clone());
        let bubble = div().min_w_0().flex().flex_col().children(content);
        let bubble = match bare {
            true => bubble.when(message.outgoing, |bubble| bubble.items_end()),
            false => {
                // A definite width — the content's own, up to the bubble's — so wrapped text is
                // laid out at the width it is drawn at.
                let width = natural_width(message, inner, ui, window) + 2. * BUBBLE_PADDING_X;
                bubble_shape(message, bubble, ui).w(px(width.max(BUBBLE_MIN_WIDTH)))
            }
        };
        bubble
            .when_some(look.marked, |bubble, done| {
                bubble.shadow(vec![gpui::BoxShadow {
                    color: UiColors::tint(ui.accent, 0.6 * (1. - done)),
                    offset: gpui::point(px(0.), px(0.)),
                    blur_radius: px(0.),
                    spread_radius: px(3.),
                }])
            })
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    this.select_down(&select_id, event, window, cx)
                }),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    this.open_menu(menu_id.clone(), None, event.position, window, cx)
                }),
            )
            .into_any_element()
    }

    /// Over the text: the author on the first of a run in a group, the forum's topic, whom it was
    /// forwarded from, the message it answers.
    fn render_heading(
        &self,
        message: &Message,
        look: &Look,
        bare: bool,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let ui = look.ui;
        let name = message
            .author
            .as_ref()
            .filter(|author| author.avatar.is_some())
            .filter(|_| !message.outgoing && look.first_of_run && !bare)
            .map(|author| {
                speaker(author.name.clone(), theme::person_color(author.color, ui))
                    .into_any_element()
            });
        // The forum topic it belongs to (part 5): its name in its color, on a faint pill of it.
        let topic = message.topic.as_ref().filter(|_| !bare).map(|topic| {
            let color = theme::person_color(topic.color, ui);
            div()
                .flex()
                .pb(px(3.))
                .child(
                    div()
                        .min_w_0()
                        .px(px(6.))
                        .rounded(px(ui::RADIUS_XS))
                        .bg(UiColors::tint(color, 0.14))
                        .text_size(px(theme::TEXT_SM))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(color)
                        .truncate()
                        .child(topic.title.clone()),
                )
                .into_any_element()
        });
        let forwarded = message.forwarded.as_ref().map(|from| {
            div()
                .pb(px(2.))
                .text_size(px(theme::TEXT_SM))
                .text_color(ui.text_muted)
                .truncate()
                .child(trf("Forwarded from {0}", &[from]))
                .into_any_element()
        });
        let quote = message
            .reply
            .as_ref()
            .map(|quote| self.render_quote(&message.id, quote, ui, cx));
        [name, topic, forwarded, quote]
            .into_iter()
            .flatten()
            .collect()
    }

    /// An advertisement's head (part 5): its label, ⋯ (what it is, a complaint), the sponsor.
    fn render_ad_head(
        &self,
        message: &Message,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let label = message.sponsored.clone().unwrap_or_default();
        let head = div()
            .flex()
            .items_center()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(theme::TEXT_SM))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(ui.text_muted)
                    .child(label),
            )
            .child(self.render_more_button(&message.id, tr("About the Ad"), ui, cx))
            .into_any_element();
        let sponsor = message.author.as_ref().map(|author| {
            speaker(author.name.clone(), theme::person_color(author.color, ui)).into_any_element()
        });
        std::iter::once(head).chain(sponsor).collect()
    }

    /// An advertisement's buttons, in its bubble.
    fn render_ad_buttons(
        &self,
        message: &Message,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if message.keyboard.is_empty() {
            return None;
        }
        let buttons = message.keyboard.iter().flatten().map(|button| {
            let (id, pressed) = (message.id.clone(), button.id.clone());
            ui::text_button(
                SharedString::from(format!("fg-ad-{id}-{}", button.id)),
                button.text.clone(),
                false,
                ui,
            )
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                cx.stop_propagation();
                this.emit(UiEvent::KeyboardPressed((id.clone(), pressed.clone())), cx)
            }))
        });
        Some(
            div()
                .pt(px(9.))
                .pb(px(3.))
                .flex()
                .flex_wrap()
                .gap(px(6.))
                .children(buttons)
                .into_any_element(),
        )
    }

    /// The bubble's foot: the reactions at the left, the time and the marks at the right; under
    /// them what became of a message that couldn't be sent.
    fn render_foot(
        &self,
        message: &Message,
        inner: f32,
        ui: UiColors,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        // The row wraps only where it has to, at the width it is drawn at: a row that may wrap is
        // measured at its narrowest, and the bubble would be taller than what is in it.
        let wraps = foot_width(message, window) > inner;
        let failed = message.delivery == Some(Delivery::Failed);
        div()
            .flex()
            .flex_col()
            .child(
                div()
                    .flex()
                    .when(wraps, |row| row.w(px(inner)).flex_wrap())
                    .items_center()
                    .gap_x(px(5.))
                    .min_h(px(META_HEIGHT))
                    .children(self.render_reaction_chips(message, ui, cx))
                    .child(render_meta(message, ui)),
            )
            .when(failed, |foot| {
                foot.child(self.render_failed(message, ui, cx))
            })
            .into_any_element()
    }

    /// "Couldn't send · Try Again": the second where the plugin offers it — the action with the
    /// icon `refresh`.
    fn render_failed(&self, message: &Message, ui: UiColors, cx: &mut Context<Self>) -> AnyElement {
        let retry =
            self.spec.message_actions.iter().find(|action| {
                action.icon.as_deref() == Some("refresh") && offers(message, action)
            });
        div()
            .flex()
            .items_center()
            .gap(px(6.))
            .py(px(3.))
            .text_size(px(theme::TEXT_SM))
            .text_color(ui.error)
            .child(icon(IconName::Error, ui.error).size(px(13.)))
            .child(div().min_w_0().truncate().child(tr("Couldn’t send")))
            .children(retry.map(|action| {
                let (id, action_id) = (message.id.clone(), action.id.clone());
                div()
                    .id(SharedString::from(format!("fg-again-{id}")))
                    .flex_none()
                    .text_color(ui.accent_text)
                    .cursor_pointer()
                    .hover(|style| style.underline())
                    .child(action.label.clone().unwrap_or_default())
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        cx.stop_propagation();
                        this.choose(&id, &action_id, None, cx)
                    }))
            }))
            .into_any_element()
    }

    /// The buttons beside the hovered message: ☺, the plugin's first action with an icon, ⋯ with
    /// all of them.
    fn render_tools(&self, message: &Message, ui: UiColors, cx: &mut Context<Self>) -> AnyElement {
        let first = self
            .spec
            .message_actions
            .iter()
            .find(|action| action.icon.is_some() && offers(message, action));
        let first = first.map(|action| {
            let glyph = action
                .icon
                .as_deref()
                .and_then(|name| plugin_icon(&self.plugin, name, &ui));
            let (id, action_id) = (message.id.clone(), action.id.clone());
            let tooltip = action.tooltip.clone().or_else(|| action.label.clone());
            tool(SharedString::from(format!("fg-act-{id}-{action_id}")), ui)
                .children(glyph.map(|glyph| glyph.render(ui.text_muted)))
                .tooltip(ui::tooltip(tooltip.unwrap_or_default(), None))
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    cx.stop_propagation();
                    let quote = this.selected_quote(&id);
                    this.choose(&id, &action_id, quote, cx)
                }))
        });
        let mut tools = div();
        tools.style().align_self = Some(gpui::AlignItems::Center);
        tools
            .flex_none()
            .flex()
            .gap(px(1.))
            .opacity(0.)
            .group_hover("fg-message", |style| style.opacity(1.))
            // A press here keeps the selection: the action quotes it.
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .children(self.render_react_button(message, ui, cx))
            .children(first)
            .child(self.render_more_button(&message.id, tr("More Actions"), ui, cx))
            .into_any_element()
    }

    /// ⋯: the message's menu under it.
    fn render_more_button(
        &self,
        message: &str,
        tooltip: &'static str,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let id = message.to_string();
        tool(SharedString::from(format!("fg-more-{id}")), ui)
            .child(icon(IconName::More, ui.text_muted).size(px(15.)))
            // Not over its own menu.
            .when(self.menu.is_none(), |button| {
                button.tooltip(ui::tooltip(tooltip, None))
            })
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                cx.stop_propagation();
                this.open_menu(id.clone(), None, event.position(), window, cx)
            }))
    }
}

/// A 26 px button beside a bubble.
pub(in crate::ui::conversation) fn tool(
    id: impl Into<gpui::ElementId>,
    ui: UiColors,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .flex_none()
        .size(px(TOOL))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(ui::RADIUS_SM))
        .cursor_pointer()
        .hover(move |style| style.bg(ui.hover))
}

/// Who speaks, in their own color.
fn speaker(name: String, color: Hsla) -> gpui::Div {
    div()
        .text_size(px(SPEAKER_SIZE))
        .line_height(px(LINE_HEIGHT))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(color)
        .truncate()
        .child(name)
}

/// The bubble's fill and corners: the one toward its author's side is sharper.
fn bubble_shape(message: &Message, bubble: gpui::Div, ui: UiColors) -> gpui::Div {
    let (left, right) = match message.outgoing {
        true => (BUBBLE_RADIUS, TAIL_RADIUS),
        false => (TAIL_RADIUS, BUBBLE_RADIUS),
    };
    bubble
        .px(px(BUBBLE_PADDING_X))
        .pt(px(BUBBLE_PADDING_TOP))
        .pb(px(BUBBLE_PADDING_BOTTOM))
        .rounded(px(BUBBLE_RADIUS))
        .rounded_tl(px(left))
        .rounded_tr(px(right))
        .map(
            |bubble| match (message.sponsored.is_some(), message.outgoing) {
                // An advertisement (part 5) isn't anybody's words: an outline, no fill.
                (true, _) => bubble.border_1().border_color(ui.divider),
                (_, true) => bubble.bg(UiColors::tint(ui.accent, 0.15)),
                (_, false) => bubble.bg(UiColors::tint(ui.foreground, 0.06)),
            },
        )
}
