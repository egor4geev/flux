use gpui::{
    AnyElement, App, Bounds, ContentMask, Entity, Hsla, Pixels, Rgba, Window, canvas, div, point,
    prelude::*, px, relative, rgb, size,
};

use crate::api::Appearance;
use crate::model::landscape::{DayPeriod, PictureSpec, SceneColors};
use crate::motion;
use crate::settings::{self, LandscapeScene};
use crate::theme::Theme;
use crate::ui::landscape::implementations::landscape_picture::picture_size;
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
            .child(mountains(surface, wanted.scene, period, picture))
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
) -> impl IntoElement {
    let asked = picture.clone();
    canvas(
        move |bounds, window, cx| {
            let theme = Theme::get(cx);
            let (size, scale) = picture_size(
                (bounds.size.width.into(), bounds.size.height.into()),
                window.scale_factor(),
            );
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
            let width = px(spec.size.0).max(bounds.size.width);
            let whole: Bounds<Pixels> = Bounds::new(
                point(bounds.center().x - width / 2., bounds.origin.y),
                size(width, bounds.size.height),
            );
            window.with_content_mask(Some(ContentMask { bounds }), |window| {
                window
                    .paint_image(whole, Default::default(), image, 0, false)
                    .ok();
            });
        },
    )
    .size_full()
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
