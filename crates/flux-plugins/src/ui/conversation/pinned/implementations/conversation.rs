use flux_plugin::api::events::UiEvent;
use flux_plugin::api::ui::{ImageShape, PinnedSpec};
use gpui::prelude::*;
use gpui::{AnyElement, ClickEvent, Context, FontWeight, SharedString, Window, div, px};

use crate::base::components as ui;
use crate::base::icons::plugin_icon;
use crate::base::theme::{self, Theme, UiColors};
use crate::ui::conversation::pinned::line;
use crate::ui::conversation::view::{Conversation, render_picture};

/// The bar's height: the title over the line.
const HEIGHT: f32 = 42.;

/// The picture before the text, square.
const PICTURE: f32 = 30.;

impl Conversation {
    /// The bar of the pinned message, when the plugin put one.
    pub(in crate::ui::conversation) fn render_pinned_bar(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let pinned = self.pinned.as_ref()?;
        let ui = Theme::ui(cx);
        let picture = pinned.image.as_ref().map(|image| {
            // The bar's own corners: a small square, whatever the message's shape.
            let spec = flux_plugin::api::ui::ImageSpec {
                shape: ImageShape::Square,
                label: None,
                play: false,
                progress: None,
                animation: None,
                ..image.clone()
            };
            div()
                .flex_none()
                .size(px(PICTURE))
                .rounded(px(ui::RADIUS_XS))
                .overflow_hidden()
                .child(render_picture(
                    &spec,
                    (PICTURE, PICTURE),
                    &self.plugin,
                    cx.entity_id(),
                    window,
                    cx,
                ))
        });
        let actions = self.pinned_actions(pinned, ui, cx);
        let message = pinned.message.clone();
        Some(
            div()
                .id("fg-pinned")
                .flex_none()
                .h(px(HEIGHT))
                .px(px(14.))
                .flex()
                .items_center()
                .gap(px(10.))
                .border_b_1()
                .border_color(ui.divider)
                .cursor_pointer()
                .hover(|style| style.bg(ui.hover))
                .active(|style| style.bg(ui.pressed))
                .child(line(pinned, ui.accent))
                .children(picture)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .text_size(px(theme::TEXT_SM))
                        .line_height(px(16.))
                        .child(
                            div()
                                .truncate()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(ui.accent_text)
                                .child(pinned.title.clone()),
                        )
                        .child(
                            div()
                                .truncate()
                                .text_color(ui.text_soft)
                                .child(pinned.text.replace('\n', " ")),
                        ),
                )
                .children(actions)
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.emit(UiEvent::PinnedClicked(message.clone()), cx)
                }))
                .into_any_element(),
        )
    }

    /// The plugin's buttons on the bar (unpin, hide it).
    fn pinned_actions(
        &self,
        pinned: &PinnedSpec,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let actions = pinned.actions.iter().map(|action| {
            let name = action.icon.clone().unwrap_or_default();
            let glyph = plugin_icon(&self.plugin, &name, &ui);
            let tooltip = action
                .tooltip
                .clone()
                .or_else(|| action.label.clone())
                .unwrap_or_default();
            let (message, id) = (pinned.message.clone(), action.id.clone());
            div()
                .id(SharedString::from(format!("fg-pinned-{}", action.id)))
                .flex_none()
                .size(px(26.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(ui::RADIUS_SM))
                .cursor_pointer()
                .hover(|style| style.bg(ui.hover))
                .active(|style| style.bg(ui.pressed))
                .children(glyph.map(|glyph| glyph.render(ui.text_muted)))
                .tooltip(ui::tooltip(tooltip, None))
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    cx.stop_propagation();
                    this.emit(UiEvent::PinnedAction((message.clone(), id.clone())), cx)
                }))
                .into_any_element()
        });
        actions.collect()
    }
}
