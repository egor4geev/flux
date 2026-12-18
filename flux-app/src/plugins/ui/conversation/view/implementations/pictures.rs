use std::path::PathBuf;

use flux_plugin::api::ui::{AvatarSpec, ImageShape, ImageSpec};
use gpui::prelude::*;
use gpui::{AnyElement, App, FontWeight, ObjectFit, Window, div, img, px};

use crate::base::icons::{IconName, icon};
use crate::base::theme::{self, Theme, UiColors};

pub(in crate::plugins::ui::conversation) const PICTURE_RADIUS: f32 = 8.;

/// A picture of `width` × `height` within `max_width` × `max_height`, never larger than itself;
/// an unknown size takes a box of 4:3.
pub(in crate::plugins::ui::conversation) fn fit(
    width: u32,
    height: u32,
    max_width: f32,
    max_height: f32,
) -> (f32, f32) {
    if width == 0 || height == 0 {
        let width = max_width.min(240.);
        return (width, (width * 0.75).min(max_height));
    }
    let (width, height) = (width as f32, height as f32);
    let scale = (max_width / width).min(max_height / height).min(1.);
    (
        (width * scale).round().max(1.),
        (height * scale).round().max(1.),
    )
}

/// A picture at `size` (logical pixels): its file decoded at that size, the blurred preview until
/// then, or a dim box; the download's progress over it; a video's ▶ in the middle and its label
/// (the length, "GIF") in a pill at the top-left corner — at the bottom's middle of a round one,
/// whose box is a square. Shared with the window's `image` element and the gallery.
pub fn render_picture(
    spec: &ImageSpec,
    size: (f32, f32),
    plugin: &str,
    view: gpui::EntityId,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let ui = Theme::ui(cx);
    let scale = window.scale_factor();
    let round = spec.shape == ImageShape::Circle;
    let size = match round {
        true => (size.0.min(size.1), size.0.min(size.1)),
        false => size,
    };
    let radius = match spec.shape {
        ImageShape::Rounded => px(PICTURE_RADIUS),
        ImageShape::Square => px(0.),
        ImageShape::Circle => px(size.0 / 2.),
    };
    let device = |side: f32| (side * scale).ceil() as u32;
    let file = spec
        .path
        .as_ref()
        .map(PathBuf::from)
        .filter(|path| crate::plugins::images::allowed(plugin, path, cx))
        .and_then(|path| {
            crate::plugins::images::file(&path, device(size.0), device(size.1), view, cx)
        });
    let shown = file.or_else(|| {
        spec.preview
            .as_ref()
            .and_then(|bytes| crate::plugins::images::preview(bytes, size.0, size.1, view, cx))
    });
    // Over the picture, white on a dark glass in both themes, as a player's controls.
    let shade = |alpha: f32| gpui::black().opacity(alpha);
    let label = spec.label.as_deref().map(|label| {
        let pill = div()
            .absolute()
            .h(px(18.))
            .px(px(6.))
            .flex()
            .items_center()
            .rounded_full()
            .bg(shade(0.55))
            .text_size(px(theme::TEXT_XS))
            .font_weight(FontWeight::MEDIUM)
            .text_color(gpui::white())
            .whitespace_nowrap()
            .child(label.replace('\n', " "));
        match round {
            true => div()
                .absolute()
                .left_0()
                .right_0()
                .bottom(px((size.1 * 0.08).max(6.)))
                .flex()
                .justify_center()
                .child(pill.relative()),
            false => pill.top(px(6.)).left(px(6.)),
        }
    });
    let play = (spec.play && spec.progress.is_none()).then(|| {
        let side = (size.0.min(size.1) * 0.28).clamp(26., 48.);
        div()
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .child(
                div()
                    .size(px(side))
                    .rounded_full()
                    .bg(shade(0.45))
                    .flex()
                    .items_center()
                    .justify_center()
                    // The triangle's weight sits left of its box: a nudge centers it by eye.
                    .child(
                        icon(IconName::Play, gpui::white())
                            .size(px((side * 0.42).round()))
                            .ml(px(side * 0.05)),
                    ),
            )
    });
    div()
        .relative()
        .flex_none()
        .w(px(size.0))
        .h(px(size.1))
        .rounded(radius)
        .overflow_hidden()
        .bg(UiColors::tint(ui.foreground, 0.06))
        .children(shown.map(|image| {
            img(image)
                .size_full()
                .rounded(radius)
                .object_fit(ObjectFit::Cover)
        }))
        .children(play)
        .children(spec.progress.map(|done| {
            div()
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(4.))
                        .px(px(8.))
                        .h(px(24.))
                        .rounded_full()
                        .bg(gpui::rgba(0x000000a0))
                        .text_size(px(theme::TEXT_XS))
                        .text_color(gpui::white())
                        .child(icon(IconName::Download, gpui::white()).size(px(12.)))
                        .child(format!("{}%", (done.clamp(0., 1.) * 100.).round() as u32)),
                )
        }))
        .children(label)
        .into_any_element()
}

/// An avatar `size` across: the picture, or the initials on the avatar color.
pub fn render_avatar(
    spec: &AvatarSpec,
    size: f32,
    plugin: &str,
    view: gpui::EntityId,
    window: &mut Window,
    cx: &mut App,
) -> gpui::Div {
    let scale = window.scale_factor();
    let device = (size * scale).ceil() as u32;
    let picture = spec
        .image
        .as_ref()
        .map(PathBuf::from)
        .filter(|path| crate::plugins::images::allowed(plugin, path, cx))
        .and_then(|path| crate::plugins::images::file(&path, device, device, view, cx));
    let initials: String = spec.initials.chars().take(2).collect();
    div()
        .flex_none()
        .size(px(size))
        .rounded_full()
        .overflow_hidden()
        .bg(theme::avatar_color(spec.color))
        .flex()
        .items_center()
        .justify_center()
        .text_color(gpui::white())
        .text_size(px((size * 0.4).round()))
        .font_weight(FontWeight::SEMIBOLD)
        .map(|avatar| match picture {
            // A pixel radius: gpui clips a picture by its own corners, not by its parent's.
            Some(image) => avatar.child(
                img(image)
                    .size_full()
                    .rounded(px(size / 2.))
                    .object_fit(ObjectFit::Cover),
            ),
            None => avatar.child(initials),
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures_fit_their_box_and_never_grow() {
        assert_eq!(fit(1000, 500, 360., 360.), (360., 180.));
        assert_eq!(fit(100, 50, 360., 360.), (100., 50.));
        assert_eq!(fit(500, 1000, 360., 360.), (180., 360.));
        assert_eq!(fit(0, 0, 360., 360.), (240., 180.));
    }
}
