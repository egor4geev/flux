use gpui::{
    AnyElement, App, Bounds, ContentMask, Corners, Entity, Hsla, Pixels, Rgba, Window, canvas, div,
    point, prelude::*, px, relative, rgb, size,
};

use crate::api::Appearance;
use crate::model::landscape::{DayPeriod, PictureSpec, SceneColors};
use crate::motion;
use crate::settings::{self, LandscapeScene, UiStyle};
use crate::theme::Theme;
use crate::ui::components::RADIUS_LG;
use crate::ui::landscape::implementations::landscape_picture::{picture_size, whole_size};
use crate::ui::landscape::{LandscapePicture, Surface};

/// The landscape of `surface`, in its place on the screen — under what the parent draws after it;
/// `None` — the user chose no picture. The parent is `relative()` and clips it.
pub fn landscape(surface: Surface, window: &mut Window, cx: &mut App) -> Option<AnyElement> {
    let wanted = settings::landscape(cx);
    if wanted.scene == LandscapeScene::Off {
        return None;
    }
    let period = DayPeriod::now(wanted.time);
    let picture = window.use_keyed_state(("landscape", surface as usize), cx, |_, cx| {
        LandscapePicture::new(cx)
    });
    let flying = wanted.motion && motion::enabled() && window.is_window_active();
    let birds = (surface.has_birds() && period != DayPeriod::Night).then(|| {
        let flock = picture.read(cx).flock.clone();
        let dark = Theme::get(cx).appearance == Appearance::Dark;
        flock.update(cx, |flock, cx| {
            flock.color = birds_color(dark, period);
            flock.place = birds_place(wanted.scene, period);
            flock.set_moving(flying, cx);
        });
        flock
    });
    if birds.is_none() {
        let flock = picture.read(cx).flock.clone();
        flock.update(cx, |flock, cx| flock.set_moving(false, cx));
    }
    let shown_at = picture.update(cx, |picture, _| {
        picture.period = period;
        picture.shown_at
    });
    // The first picture comes a moment after the screen: it fades in instead of popping up.
    let appeared = shown_at.map_or(0., |since| motion::animate(since, motion::FADE, window));
    let viewport = window.viewport_size();
    let place = div().absolute().left_0().w_full().overflow_hidden();
    let place = match surface {
        Surface::Start => place.top_0().h(px(Surface::panorama_height((
            viewport.width.into(),
            viewport.height.into(),
        )))),
        Surface::NewChat => place.bottom(relative(0.02)).h(relative(0.87)),
        Surface::EmptyEditor => place.bottom_0().h(relative(0.46)),
        _ => place.top_0().h_full(),
    };
    Some(
        place
            .opacity(appeared)
            .child(mountains(surface, wanted.scene, period, picture, cx))
            .children(birds.map(|birds| div().absolute().inset_0().child(birds)))
            .into_any_element(),
    )
}

/// The color of the sky where the panorama of the start page begins: the window's header above it.
/// With no picture — the page's background.
pub fn landscape_sky(cx: &App) -> Hsla {
    let theme = Theme::get(cx);
    let wanted = settings::landscape(cx);
    if wanted.scene == LandscapeScene::Off {
        return theme.ui.editor;
    }
    let period = DayPeriod::now(wanted.time);
    let dark = theme.appearance == Appearance::Dark;
    let sky = rgb(SceneColors::of(wanted.scene, period, dark).sky);
    let page = Rgba::from(theme.ui.editor);
    let strength = Surface::Start.composition(wanted.scene, period).opacity;
    let mix = |sky: f32, page: f32| page + (sky - page) * strength;
    Rgba {
        r: mix(sky.r, page.r),
        g: mix(sky.g, page.g),
        b: mix(sky.b, page.b),
        a: 1.,
    }
    .into()
}

/// The prepared picture over the whole element; it is drawn as wide as it was prepared and cut at
/// the sides, so the sun stays round.
fn mountains(
    surface: Surface,
    scene: LandscapeScene,
    period: DayPeriod,
    picture: Entity<LandscapePicture>,
    cx: &App,
) -> impl IntoElement + use<> {
    let asked = picture.clone();
    let radius = match (surface, settings::ui_style(cx)) {
        // At the bottom of an island, inside its border.
        (Surface::EmptyEditor, UiStyle::Islands) => RADIUS_LG - 1.,
        _ => 0.,
    };
    let whole = surface == Surface::Sample;
    canvas(
        move |bounds, window, cx| {
            let theme = Theme::get(cx);
            let place = (bounds.size.width.into(), bounds.size.height.into());
            let scale = window.scale_factor();
            let (size, scale) = match whole {
                true => whole_size(place, scale),
                false => picture_size(place, scale),
            };
            let spec = PictureSpec {
                scene,
                period,
                dark: theme.appearance == Appearance::Dark,
                background: u32::from(Rgba::from(theme.ui.editor)) >> 8,
                size,
                scale,
                composition: surface.composition(scene, period),
            };
            asked.update(cx, |picture, cx| picture.want(spec, cx));
        },
        move |bounds, _, window, cx| {
            let Some((spec, image)) = picture.read(cx).shown.clone() else {
                return;
            };
            if whole {
                let corners = Corners::all(px(RADIUS_LG - 1.));
                window.paint_image(bounds, corners, image, 0, false).ok();
                return;
            }
            let width = px(spec.size.0).max(bounds.size.width);
            let whole: Bounds<Pixels> = Bounds::new(
                point(bounds.center().x - width / 2., bounds.origin.y),
                size(width, bounds.size.height),
            );
            for bounds in rounded_parts(bounds, radius, window.scale_factor()) {
                window.with_content_mask(Some(ContentMask { bounds }), |window| {
                    window
                        .paint_image(whole, Default::default(), image.clone(), 0, false)
                        .ok();
                });
            }
        },
    )
    .size_full()
}

/// `bounds` with round corners of `radius` at the bottom, in rectangles: a clip can be nothing else.
/// Along the corners — a row of the screen's pixels each, the rest is one piece.
fn rounded_parts(bounds: Bounds<Pixels>, radius: f32, scale: f32) -> Vec<Bounds<Pixels>> {
    let rows = (radius * scale).round() as usize;
    if rows == 0 {
        return vec![bounds];
    }
    let row = 1. / scale;
    // On the grid of the screen, so that no pixel falls into two rows.
    let bottom = (f32::from(bounds.bottom()) * scale).round() / scale;
    let corners = px(bottom - rows as f32 * row);
    let mut parts = vec![Bounds::from_corners(
        bounds.origin,
        point(bounds.right(), corners),
    )];
    parts.extend((0..rows).map(|index| {
        let down = (index as f32 + 0.5) * row;
        let inset = px(radius - (radius * radius - down * down).max(0.).sqrt());
        let top = corners + px(index as f32 * row);
        Bounds::from_corners(
            point(bounds.left() + inset, top),
            point(bounds.right() - inset, top + px(row)),
        )
    }));
    parts
}

fn birds_color(dark: bool, period: DayPeriod) -> Hsla {
    let color: Hsla = rgb(if dark { 0xe7edf4 } else { 0x415575 }).into();
    color.opacity(if period == DayPeriod::Day { 0.57 } else { 0.67 })
}

/// Away from the sun and from the tops.
fn birds_place(scene: LandscapeScene, period: DayPeriod) -> (f32, f32) {
    let left = match (scene, period) {
        (LandscapeScene::Kamchatka, _) => 0.59,
        (LandscapeScene::Fuji, _) => 0.38,
        (_, DayPeriod::Evening) => 0.35,
        _ => 0.62,
    };
    (left, 0.15)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn square_corners_are_one_piece() {
        let bounds = Bounds::new(point(px(10.), px(20.)), size(px(300.), px(200.)));
        assert_eq!(rounded_parts(bounds, 0., 2.), vec![bounds]);
    }

    #[test]
    fn round_corners_are_cut_by_rows_without_gaps() {
        let bounds = Bounds::new(point(px(10.), px(20.)), size(px(300.), px(200.)));
        let parts = rounded_parts(bounds, 13., 2.);
        assert_eq!(parts.len(), 27);
        assert_eq!(parts[0].size.width, bounds.size.width);
        assert_eq!(parts[26].bottom(), bounds.bottom());
        for pair in parts.windows(2) {
            assert_eq!(pair[0].bottom(), pair[1].top());
            assert!(pair[1].size.width <= pair[0].size.width);
            assert!((pair[1].center().x - bounds.center().x).abs() < px(0.01));
        }
        // The lowest row begins almost a radius away from the side.
        assert!(parts[26].left() - bounds.left() > px(9.));
    }
}
