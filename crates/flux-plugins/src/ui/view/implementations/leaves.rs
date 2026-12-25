use flux_plugin::api::ui::{Element, ElementKind};

use gpui::prelude::*;
use gpui::{AnyElement, Context, Window, div, px};

use crate::base::components::{self as ui, GAP};
use crate::base::markdown;
use crate::base::notifications::{Progress, progress_bar};
use crate::base::theme::Theme;
use crate::ui::view::{Parent, PluginView, TEXT_SIZE};

/// An `avatar` element (API 0.5): the size of a chat header's.
const HEADER_AVATAR: f32 = 36.;

/// Around a divider in a column: the blocks' gap and this more on each side — a new section.
const DIVIDER_MARGIN: f32 = 4.;

impl PluginView {
    /// An element without children: a text, a button, a field, a tree.
    pub(in crate::ui::view) fn render_leaf(
        &self,
        element: &Element,
        index: usize,
        parent: Parent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ui = Theme::ui(cx);
        let id = element.id.as_str();
        match &element.kind {
            ElementKind::Text(spans) => self.render_text(index, spans, parent, cx),
            ElementKind::Markdown(_) => match self.markdown.get(id) {
                Some(markdown) => div()
                    .min_w_0()
                    .text_size(px(TEXT_SIZE))
                    .child(markdown::render(
                        &markdown.blocks,
                        ui.foreground,
                        Theme::get(cx),
                    ))
                    .into_any_element(),
                None => div().into_any_element(),
            },
            ElementKind::Button(spec) => self.render_button(index, id, spec, cx),
            ElementKind::TextField(_) => self.render_field(id, cx),
            ElementKind::Toggle(spec) => self.render_toggle(id, spec, parent, cx),
            ElementKind::Tree(spec) => self.render_tree(index, id, spec, window, cx),
            ElementKind::Divider => match parent.is_row() {
                true => div()
                    .flex_none()
                    .w(px(1.))
                    .h(px(16.))
                    .mx_1()
                    .bg(ui.divider)
                    .into_any_element(),
                false => ui::divider(ui)
                    .mx(px(if parent.insets() { GAP } else { 0. }))
                    .my(px(DIVIDER_MARGIN))
                    .into_any_element(),
            },
            ElementKind::Spacer => div().flex_1().into_any_element(),
            ElementKind::Progress(fraction) => div()
                .w_full()
                .flex()
                .flex_col()
                .child(progress_bar(
                    match fraction {
                        Some(done) => Progress::Fraction(*done),
                        None => Progress::Indeterminate,
                    },
                    ui,
                ))
                .into_any_element(),
            ElementKind::Badge(spec) => self.render_badge(index, id, spec, cx),
            ElementKind::Properties(properties) => {
                self.render_properties(id, properties, parent, cx)
            }
            _ => self.render_media(element, index, window, cx),
        }
    }

    /// A picture, a header, a code, a gallery, a conversation.
    fn render_media(
        &self,
        element: &Element,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let natural = self.natural(index);
        let id = element.id.as_str();
        match &element.kind {
            ElementKind::Image(spec) => self.render_image(id, spec, window, cx),
            ElementKind::Avatar(spec) => div()
                .flex()
                .child(crate::conversation::render_avatar(
                    spec,
                    self.style_width(index).unwrap_or(HEADER_AVATAR),
                    &self.plugin,
                    cx.entity_id(),
                    window,
                    cx,
                ))
                .into_any_element(),
            ElementKind::Qr(text) => match self.style_width(index) {
                Some(size) => crate::qr::render_sized(text, size).into_any_element(),
                None => div()
                    .w_full()
                    .flex()
                    .justify_center()
                    .child(crate::qr::render(text))
                    .into_any_element(),
            },
            ElementKind::Header(spec) => self.render_header_element(id, spec, window, cx),
            ElementKind::Gallery(_) => match self.galleries.get(id) {
                Some((gallery, _)) => div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .when(!natural, |block| block.flex_1().min_h_0())
                    .child(gallery.clone())
                    .into_any_element(),
                None => div().into_any_element(),
            },
            ElementKind::Conversation(_) => match self.conversations.get(id) {
                Some((conversation, _)) => {
                    let ui = Theme::ui(cx);
                    let corners = self.window_corners(index, cx);
                    div()
                        .flex_1()
                        .min_h_0()
                        .w_full()
                        .flex()
                        .flex_col()
                        .when(self.chrome == crate::ui::view::Chrome::Window, |feed| {
                            feed.bg(ui.editor)
                                .rounded_bl(corners.bottom_left)
                                .rounded_br(corners.bottom_right)
                        })
                        .child(conversation.clone())
                        .into_any_element()
                }
                None => div().into_any_element(),
            },
            _ => div().into_any_element(),
        }
    }
}
