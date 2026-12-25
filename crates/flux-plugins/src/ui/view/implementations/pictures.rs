use flux_plugin::api::events::UiEvent;
use flux_plugin::api::ui::{HeaderSpec, ImageSpec};

use gpui::prelude::*;
use gpui::{AnyElement, ClickEvent, Context, ElementId, FontWeight, SharedString, Window, div, px};

use crate::base::components as ui;
use crate::base::theme::{self, Theme};
use crate::model::view::single_line;
use crate::ui::view::{CONTENT_INSET, PluginView, styled};

/// A `header` element's (API 0.5): a chat's over its feed, a profile's large one.
const HEADER_ELEMENT_AVATAR: f32 = 32.;

const PROFILE_AVATAR: f32 = 64.;

impl PluginView {
    /// A picture (API 0.5): as wide as the column lets it, up to its own size; a click is
    /// `clicked`.
    pub(in crate::ui::view) fn render_image(
        &self,
        id: &str,
        spec: &ImageSpec,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let column = self
            .content_bounds
            .get()
            .map(|bounds| f32::from(bounds.size.width) - 2. * CONTENT_INSET)
            .filter(|width| *width > 0.)
            .unwrap_or(self.width.get() - 2. * CONTENT_INSET);
        let (width, height) = match (spec.width, spec.height) {
            (0, _) | (_, 0) => (column.min(240.), column.min(240.) * 0.75),
            (width, height) => {
                let scale = (column / width as f32).min(1.);
                (width as f32 * scale, height as f32 * scale)
            }
        };
        let picture = crate::conversation::render_picture(
            spec,
            (width.max(1.), height.max(1.)),
            &self.plugin,
            cx.entity_id(),
            window,
            cx,
        );
        let element = id.to_string();
        div()
            .id(SharedString::from(format!("plugin-image-{id}")))
            .flex_none()
            .cursor_pointer()
            .child(picture)
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.emit(&element, UiEvent::Clicked, cx)
            }))
            .into_any_element()
    }

    /// A header (API 0.5): the avatar, the title and the line under it — a chat's over its feed;
    /// `large`, a profile's top: the large avatar beside the title and the line. The whole of
    /// it is a button (`clicked`), lit while the mouse is over it.
    pub(in crate::ui::view) fn render_header_element(
        &self,
        id: &str,
        spec: &HeaderSpec,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ui = Theme::ui(cx);
        let avatar = spec.avatar.as_ref().map(|avatar| {
            crate::conversation::render_avatar(
                avatar,
                if spec.large {
                    PROFILE_AVATAR
                } else {
                    HEADER_ELEMENT_AVATAR
                },
                &self.plugin,
                cx.entity_id(),
                window,
                cx,
            )
        });
        let title = div()
            .min_w_0()
            .max_w_full()
            .truncate()
            .font_weight(FontWeight::SEMIBOLD)
            .text_size(px(if spec.large { 17. } else { 13.5 }))
            .text_color(ui.foreground)
            .child(single_line(&spec.title));
        let subtitle = (!spec.subtitle.is_empty()).then(|| {
            div()
                .min_w_0()
                .max_w_full()
                .truncate()
                .text_size(px(theme::TEXT_SM))
                .text_color(ui.text_muted)
                .child(styled(&spec.subtitle, ui, false, true))
        });
        let element = id.to_string();
        let header = div()
            .id(ElementId::Name(format!("plugin-header-{id}").into()))
            .w_full()
            .min_w_0()
            .rounded(px(ui::RADIUS_MD))
            .cursor_pointer()
            .hover(move |style| style.bg(ui.hover))
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.emit(&element, UiEvent::Clicked, cx)
            }));
        match spec.large {
            true => header
                .flex()
                .items_center()
                .gap(px(14.))
                .px(px(8.))
                .py(px(4.))
                .children(avatar)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(2.))
                        .child(title)
                        .children(subtitle),
                )
                .into_any_element(),
            false => header
                .flex()
                .items_center()
                .gap(px(10.))
                .px(px(6.))
                .py(px(4.))
                .children(avatar)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(1.))
                        .child(title)
                        .children(subtitle),
                )
                .into_any_element(),
        }
    }
}
