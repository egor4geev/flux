#[cfg(target_os = "macos")]
use flux_media::video::Frame;
use gpui::prelude::*;
use gpui::{AnyElement, Div, Hsla, ObjectFit, PathBuilder, Pixels, canvas, div, img, point, px};

use crate::base::icons::{IconName, icon};
use crate::base::theme::{self, UiColors};
use crate::i18n::tr;
use crate::plugins::model::conversation::media::Shown;

/// ▶ for a button `side` across: the triangle nudged right, where its weight looks centered.
pub(in crate::plugins::ui::conversation::media) fn play_glyph(
    side: f32,
    color: Hsla,
) -> AnyElement {
    icon(IconName::Play, color)
        .size(px((side * 0.42).round()))
        .ml(px(side * 0.05))
        .into_any_element()
}

/// ⏸: two bars, `side` tall.
pub(in crate::plugins::ui::conversation::media) fn pause_glyph(side: f32, color: Hsla) -> Div {
    let bar = || {
        div()
            .w(px((side * 0.24).round().max(2.)))
            .h(px(side))
            .rounded(px(1.))
            .bg(color)
    };
    div()
        .flex()
        .items_center()
        .gap(px((side * 0.22).round().max(2.)))
        .child(bar())
        .child(bar())
}

/// The speed's pill: "1×", "1.5×", "2×".
pub(in crate::plugins::ui::conversation::media) fn speed_pill(
    id: impl Into<gpui::ElementId>,
    speed: f32,
    ui: UiColors,
) -> gpui::Stateful<Div> {
    let label = match speed.fract() == 0. {
        true => format!("{}×", speed as u32),
        false => format!("{speed:.1}×").replace('.', tr(".")),
    };
    div()
        .id(id)
        .flex_none()
        .h(px(16.))
        .px(px(4.))
        .flex()
        .items_center()
        .rounded(px(4.))
        .border_1()
        .border_color(ui.accent_text)
        .text_size(px(theme::TEXT_XS))
        .font_weight(gpui::FontWeight::MEDIUM)
        .text_color(ui.accent_text)
        .cursor_pointer()
        .hover(|style| style.bg(ui.hover))
        .child(label)
}

/// A frame of a video at `size`, its corners rounded by `radius`.
pub(in crate::plugins::ui::conversation::media) fn draw_frame(
    frame: &Shown,
    size: (f32, f32),
    radius: Pixels,
    round: bool,
) -> AnyElement {
    match frame {
        Shown::Image(image) => img(image.clone())
            .w(px(size.0))
            .h(px(size.1))
            .map(|image| match round {
                true => image.rounded_full(),
                false => image.rounded(radius),
            })
            .object_fit(ObjectFit::Cover)
            .into_any_element(),
        Shown::Surface(frame) => match frame {
            #[cfg(target_os = "macos")]
            // The decoder's buffer fit into the box (its corners rounded where it is drawn — a
            // surface can't be cut to cover the box): the box has the video's proportions.
            Frame::Surface(buffer) => gpui::surface(buffer.clone())
                .w(px(size.0))
                .h(px(size.1))
                .object_fit(ObjectFit::Contain)
                .map(|surface| match round {
                    true => surface.rounded_full(),
                    false => surface.rounded(radius),
                })
                .into_any_element(),
            _ => div().into_any_element(),
        },
    }
}

/// A ring `side` across: the track, and the arc of `fraction` from the top, clockwise.
pub(in crate::plugins::ui::conversation::media) fn ring(
    side: f32,
    line: f32,
    fraction: f32,
    color: Hsla,
    track: Hsla,
) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let center = bounds.center();
            let radius = px((side - line) / 2.);
            let top = point(center.x, center.y - radius);
            let bottom = point(center.x, center.y + radius);
            let circle = |path: &mut PathBuilder| {
                path.move_to(top);
                path.arc_to(point(radius, radius), px(0.), false, true, bottom);
                path.arc_to(point(radius, radius), px(0.), false, true, top);
            };
            let mut back = PathBuilder::stroke(px(line));
            circle(&mut back);
            if let Ok(path) = back.build() {
                window.paint_path(path, track);
            }
            let fraction = fraction.clamp(0., 1.);
            if fraction < 0.005 {
                return;
            }
            let mut arc = PathBuilder::stroke(px(line));
            if fraction >= 0.995 {
                circle(&mut arc);
            } else {
                let angle = fraction * std::f32::consts::TAU;
                let end = point(
                    center.x + radius * angle.sin(),
                    center.y - radius * angle.cos(),
                );
                arc.move_to(top);
                arc.arc_to(point(radius, radius), px(0.), fraction > 0.5, true, end);
            }
            if let Ok(path) = arc.build() {
                window.paint_path(path, color);
            }
        },
    )
    .size(px(side))
    .flex_none()
}
