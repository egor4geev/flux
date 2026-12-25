use flux_plugin::api::ui::{Element, ElementKind};

use gpui::prelude::*;
use gpui::{AnyElement, Context, Window, div, px};

use crate::base::components::{self as ui, GAP};
use crate::base::markdown;
use crate::base::notifications::{Progress, progress_bar};
use crate::base::theme::Theme;
use crate::ui::view::{
    CancelField, FIELD_CONTEXT, FieldInput, Parent, PluginView, SubmitField, TEXT_SIZE, styled,
};

/// An `avatar` element (API 0.5): the size of a chat header's.
const HEADER_AVATAR: f32 = 36.;

/// Around a divider in a column: the blocks' gap and this more on each side — a new section.
const DIVIDER_MARGIN: f32 = 4.;

impl PluginView {
    /// An element without children: a text, a button, a field, a tree.
    pub(in crate::ui::view) fn render_leaf(
        &self,
        element: &Element,
        parent: Parent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ui = Theme::ui(cx);
        let id = element.id.as_str();
        match &element.kind {
            ElementKind::Text(spans) => div()
                .min_w_0()
                .text_size(px(TEXT_SIZE))
                .when(parent == Parent::Row, |text| text.truncate())
                .child(styled(spans, ui, false, parent == Parent::Row))
                .into_any_element(),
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
            ElementKind::Button(spec) => self.render_button(id, spec, cx),
            ElementKind::TextField(_) => self.render_field(id, cx),
            ElementKind::Toggle(spec) => self.render_toggle(id, spec, parent, cx),
            ElementKind::Tree(spec) => self.render_tree(id, spec, cx),
            ElementKind::Divider => match parent {
                Parent::Row => div()
                    .flex_none()
                    .w(px(1.))
                    .h(px(16.))
                    .mx_1()
                    .bg(ui.divider)
                    .into_any_element(),
                _ => ui::divider(ui)
                    .mx(px(GAP))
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
            ElementKind::Badge(spec) => self.render_badge(id, spec, cx),
            ElementKind::Properties(properties) => self.render_properties(id, properties, cx),
            _ => self.render_media(element, window, cx),
        }
    }

    /// A picture, a header, a code, a gallery, a conversation.
    fn render_media(
        &self,
        element: &Element,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let natural = self.natural_height();
        let id = element.id.as_str();
        match &element.kind {
            ElementKind::Image(spec) => self.render_image(id, spec, window, cx),
            ElementKind::Avatar(spec) => div()
                .flex()
                .child(crate::conversation::render_avatar(
                    spec,
                    HEADER_AVATAR,
                    &self.plugin,
                    cx.entity_id(),
                    window,
                    cx,
                ))
                .into_any_element(),
            ElementKind::Qr(text) => div()
                .w_full()
                .flex()
                .justify_center()
                .child(crate::qr::render(text))
                .into_any_element(),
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
                Some((conversation, _)) => div()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .flex()
                    .flex_col()
                    .child(conversation.clone())
                    .into_any_element(),
                None => div().into_any_element(),
            },
            _ => div().into_any_element(),
        }
    }

    /// A field: one line of it, or several.
    fn render_field(&self, id: &str, cx: &mut Context<Self>) -> AnyElement {
        match self.fields.get(id).map(|field| &field.input) {
            Some(FieldInput::Line(input)) => {
                let element = id.to_string();
                // In a row, as the project search query: the field takes the row's width.
                let cancelled = element.clone();
                div()
                    .key_context(FIELD_CONTEXT)
                    .w_full()
                    .flex()
                    .items_center()
                    .on_action(cx.listener(move |this, _: &SubmitField, _, cx| {
                        this.submit_field(&element, cx)
                    }))
                    .on_action(cx.listener(move |this, _: &CancelField, _, cx| {
                        this.cancel_field(&cancelled, cx)
                    }))
                    .child(div().flex_1().min_w_0().flex().child(input.clone()))
                    .into_any_element()
            }
            Some(FieldInput::Lines(input)) => self.render_lines(id, input, cx),
            None => div().into_any_element(),
        }
    }
}
