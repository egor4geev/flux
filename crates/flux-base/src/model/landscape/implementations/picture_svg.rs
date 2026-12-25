//! The whole picture of a screen as SVG text: the sky with its stars, the sun or the moon, the
//! ridges with the air between them, the water, and the screen's background coming through — in the
//! clear place behind the logo and where the mountains melt away. The picture is opaque.

use std::fmt::Write as _;

use crate::model::landscape::{
    DayPeriod, DetailInk, HORIZON, Halo, PictureSpec, Ridge, SceneColors, SceneRandom, Terrain,
    VIEW_HEIGHT, VIEW_WIDTH,
};
use crate::settings::LandscapeScene;

/// In a window narrower than this the mountains are drawn wider than the picture and cut at its
/// sides: squeezed whole, they would be a fence.
const NARROW: f32 = 650.;
const NARROW_STRETCH: f32 = 1.35;

/// A color for the picture. The red and the blue change places: gpui hands an SVG picture's RGBA
/// pixels to the graphics card as BGRA, as they are.
fn ink(color: u32) -> String {
    let (red, green, blue) = (color >> 16 & 0xff, color >> 8 & 0xff, color & 0xff);
    format!("#{blue:02x}{green:02x}{red:02x}")
}

/// The picture as SVG text, `size × scale` pixels large.
pub fn picture_svg(spec: &PictureSpec) -> String {
    let (width, height) = spec.size;
    let colors = SceneColors::of(spec.scene, spec.period, spec.dark);
    let terrain = Terrain::new(spec.scene, spec.composition.wooded);
    let (mut defs, mut body) = (String::new(), String::new());
    write!(
        body,
        r#"<rect width="{width}" height="{height}" fill="{}"/><g opacity="{}">"#,
        ink(spec.background),
        spec.composition.opacity
    )
    .ok();
    sky(&mut defs, &mut body, spec, &colors);
    orb(&mut defs, &mut body, spec);
    land(&mut defs, &mut body, spec, &terrain, &colors);
    if let Some(halo) = spec.composition.halo {
        clear_place(&mut defs, &mut body, spec, halo);
    }
    fade(&mut defs, &mut body, spec);
    body.push_str("</g>");
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="{}" height="{}" viewBox="0 0 {width} {height}"><defs>{defs}</defs>{body}</svg>"#,
        (width * spec.scale).round(),
        (height * spec.scale).round(),
    )
}

/// The sky, and the stars of a night.
fn sky(defs: &mut String, body: &mut String, spec: &PictureSpec, colors: &SceneColors) {
    let (width, height) = spec.size;
    write!(
        defs,
        r#"<linearGradient id="sky" x2="0" y2="1">{}</linearGradient>"#,
        sky_stops(colors)
    )
    .ok();
    write!(
        body,
        r#"<rect width="{width}" height="{height}" fill="url(#sky)"/>"#
    )
    .ok();
    if spec.period == DayPeriod::Night {
        // Their own numbers: the mountains are the same by night.
        let mut random = SceneRandom::new(79);
        for _ in 0..120 {
            let (x, y) = (random.next() * width, random.next() * height * 0.56);
            let (radius, light) = (random.next() * 0.75 + 0.4, random.next() * 0.65 + 0.3);
            write!(
                body,
                r##"<circle cx="{x:.1}" cy="{y:.1}" r="{radius:.2}" fill="#ffffff" opacity="{light:.2}"/>"##
            )
            .ok();
        }
    }
}

fn sky_stops(colors: &SceneColors) -> String {
    format!(
        r#"<stop stop-color="{}"/><stop offset=".62" stop-color="{}"/>"#,
        ink(colors.sky),
        ink(colors.haze)
    )
}

/// A day has neither a sun nor a moon, but the pale sun of Fuji.
fn has_orb(spec: &PictureSpec) -> bool {
    spec.period != DayPeriod::Day || spec.scene == LandscapeScene::Fuji
}

/// The mask of a glow that is higher than the picture: the header of the window above it is of the plain color of
/// the sky, and a glow cut there would show a straight edge. It comes to nothing at the top over `height`.
fn fade_at_the_top(defs: &mut String, (width, whole): (f32, f32), height: f32) {
    write!(
        defs,
        concat!(
            r##"<linearGradient id="lid" gradientUnits="userSpaceOnUse" x1="0" y1="0" x2="0" y2="{2:.1}">"##,
            r##"<stop offset="0" stop-color="#fff" stop-opacity="0"/>"##,
            r##"<stop offset="1" stop-color="#fff"/></linearGradient>"##,
            r##"<mask id="under" maskUnits="userSpaceOnUse" x="0" y="0" width="{0:.1}" height="{1:.1}">"##,
            r##"<rect width="{0:.1}" height="{1:.1}" fill="url(#lid)"/></mask>"##,
        ),
        width, whole, height
    )
    .ok();
}

/// The sun or the moon with its glow.
fn orb(defs: &mut String, body: &mut String, spec: &PictureSpec) {
    if !has_orb(spec) {
        return;
    }
    let (width, height) = spec.size;
    // The disc, its glow, how strong the glow is, how far it spreads and how soft it is.
    let (disc, glow, strength, spread, blur) = match spec.period {
        DayPeriod::Morning => (0xfffad9, 0xffe2a7, 0.51, 25., 58.),
        DayPeriod::Day => (0xef9c94, 0xef9c94, 0., 0., 1.),
        DayPeriod::Evening => (0xffefba, 0xffba91, 0.48, 20., 55.),
        DayPeriod::Night => (0xfff9de, 0xfff8cc, 0.29, 7., 34.),
    };
    let (left, top) = match (spec.scene, spec.period) {
        (LandscapeScene::Fuji, _) => (0.26, 0.15),
        (LandscapeScene::Kamchatka, _) => (0.32, 0.13),
        (_, DayPeriod::Evening) => (0.69, 0.14),
        (_, DayPeriod::Night) => (0.73, 0.13),
        _ => (0.25, 0.2),
    };
    let across: f32 = if spec.period == DayPeriod::Night {
        (width * 0.024).clamp(20., 55.)
    } else {
        (width * 0.042).clamp(25., 108.)
    };
    let radius = across / 2.;
    let (x, y) = (width * left + radius, height * top + radius);
    if strength > 0. {
        let edge = radius + spread;
        let reach = edge + blur;
        defs.push_str(r#"<radialGradient id="glow">"#);
        for step in 0..=10 {
            let at = step as f32 / 10.;
            // A blurred disc: half as strong at its edge, gone a blur away from it.
            let past = ((at * reach - (edge - blur)) / (2. * blur)).clamp(0., 1.);
            let light = strength * (1. - past * past * (3. - 2. * past));
            write!(
                defs,
                r#"<stop offset="{at}" stop-color="{}" stop-opacity="{light:.3}"/>"#,
                ink(glow)
            )
            .ok();
        }
        defs.push_str("</radialGradient>");
        let under = match reach > y {
            true => {
                fade_at_the_top(defs, spec.size, y * 0.6);
                r##" mask="url(#under)""##
            }
            false => "",
        };
        write!(
            body,
            r#"<circle cx="{x:.1}" cy="{y:.1}" r="{reach:.1}" fill="url(#glow)"{under}/>"#
        )
        .ok();
    }
    write!(
        body,
        r#"<circle cx="{x:.1}" cy="{y:.1}" r="{radius:.1}" fill="{}"/>"#,
        ink(disc)
    )
    .ok();
}

/// The ridges from the far one to the near one, and the water with their reflection. Their slopes are part air, so the
/// sky lies behind them once more: the sun and its glow stay behind the mountains.
fn land(
    defs: &mut String,
    body: &mut String,
    spec: &PictureSpec,
    terrain: &Terrain,
    colors: &SceneColors,
) {
    let (width, height) = spec.size;
    let stretch = if width < NARROW { NARROW_STRETCH } else { 1. };
    write!(
        body,
        r#"<g transform="translate({:.2} 0) scale({:.5} {:.5})">"#,
        width * (1. - stretch) / 2.,
        width * stretch / VIEW_WIDTH,
        height / VIEW_HEIGHT
    )
    .ok();
    if has_orb(spec) {
        write!(
            defs,
            r#"<linearGradient id="air" gradientUnits="userSpaceOnUse" x1="0" y1="0" x2="0" y2="{VIEW_HEIGHT}">{}</linearGradient>"#,
            sky_stops(colors)
        )
        .ok();
        let silhouettes: String = terrain.ridges.iter().map(silhouette).collect();
        write!(body, r#"<path d="{silhouettes}" fill="url(#air)"/>"#).ok();
    }
    body.push_str(r#"<g id="land">"#);
    for (index, ridge) in terrain.ridges.iter().enumerate() {
        if index == 3 && spec.scene == LandscapeScene::Kamchatka {
            // The smoke of the near volcano.
            write!(
                body,
                r#"<path d="M303 51Q287 46 299 39Q315 31 293 29T272 20Q257 22 245 14L206 6Q264 6 286 12Q321 10 313 24Q337 26 315 38L315 53Z" fill="{}" opacity=".45"/>"#,
                ink(colors.snow)
            )
            .ok();
        }
        mountains(defs, body, index, ridge, colors);
    }
    body.push_str("</g>");
    if !terrain.glints.is_empty() {
        water(defs, body, terrain, colors);
    }
    body.push_str("</g>");
}

/// A ridge from its crest down to the bottom of the picture, without its pines.
fn slopes(ridge: &Ridge) -> String {
    let step = VIEW_WIDTH / (ridge.heights.len() - 1) as f32;
    let mut line = String::new();
    for (at, height) in ridge.heights.iter().enumerate() {
        let command = if at == 0 { 'M' } else { 'L' };
        write!(line, "{command}{:.1} {height:.1}", at as f32 * step).ok();
    }
    write!(line, "V{VIEW_HEIGHT}H0Z").ok();
    line
}

fn silhouette(ridge: &Ridge) -> String {
    slopes(ridge) + &ridge.pines
}

fn mountains(
    defs: &mut String,
    body: &mut String,
    index: usize,
    ridge: &Ridge,
    colors: &SceneColors,
) {
    let tone = ink(colors.ridges[index]);
    let line = slopes(ridge);
    // A bare ridge dissolves into the haze below it; a wooded one stays solid.
    let (at, foot, foot_opacity) = if ridge.pines.is_empty() {
        (0.81, ink(colors.haze), 0.75)
    } else {
        (1., tone.clone(), 0.65)
    };
    write!(
        defs,
        r#"<linearGradient id="ridge{index}" x2="0" y2="1"><stop stop-color="{tone}"/><stop offset="{at}" stop-color="{foot}" stop-opacity="{foot_opacity}"/></linearGradient>"#
    )
    .ok();
    write!(
        body,
        r#"<path d="{line}{}" fill="url(#ridge{index})"/>"#,
        ridge.pines
    )
    .ok();
    if ridge.details.is_empty() {
        return;
    }
    write!(
        defs,
        r#"<clipPath id="clip{index}"><path d="{line}"/></clipPath>"#
    )
    .ok();
    write!(body, r#"<g clip-path="url(#clip{index})">"#).ok();
    for detail in &ridge.details {
        let color = match detail.ink {
            DetailInk::Snow => colors.snow,
            DetailInk::Rock => colors.ridges[3],
        };
        write!(
            body,
            r#"<path d="{}" fill="{}" opacity="{}"/>"#,
            detail.path,
            ink(color),
            detail.opacity
        )
        .ok();
    }
    body.push_str("</g>");
}

fn water(defs: &mut String, body: &mut String, terrain: &Terrain, colors: &SceneColors) {
    let depth = VIEW_HEIGHT - HORIZON;
    write!(
        defs,
        r#"<linearGradient id="water" x2="0" y2="1"><stop stop-color="{}"/><stop offset="1" stop-color="{}"/></linearGradient><clipPath id="lake"><rect y="{HORIZON}" width="{VIEW_WIDTH}" height="{depth}"/></clipPath>"#,
        ink(colors.haze),
        ink(colors.ridges[2])
    )
    .ok();
    write!(
        body,
        r##"<g clip-path="url(#lake)"><rect y="{HORIZON}" width="{VIEW_WIDTH}" height="{depth}" fill="url(#water)"/><use xlink:href="#land" transform="translate(0 431) scale(1 -.62)" opacity=".34"/></g>"##
    )
    .ok();
    for (x, y, length, thickness) in &terrain.glints {
        write!(
            body,
            r#"<path d="M{x} {y}h{length}" stroke="{}" stroke-width="{thickness:.1}" opacity=".63"/>"#,
            ink(colors.snow)
        )
        .ok();
    }
}

fn clear_place(defs: &mut String, body: &mut String, spec: &PictureSpec, halo: Halo) {
    let (width, height) = spec.size;
    let background = ink(spec.background);
    write!(
        defs,
        r#"<radialGradient id="halo" gradientUnits="userSpaceOnUse" cx="0" cy="0" r="1" gradientTransform="translate({:.1} {:.1}) scale({:.1} {:.1})"><stop offset="{}" stop-color="{background}"/><stop offset="{}" stop-color="{background}" stop-opacity="0"/></radialGradient>"#,
        width * halo.center.0,
        height * halo.center.1,
        width * halo.radius.0,
        height * halo.radius.1,
        halo.from,
        halo.to
    )
    .ok();
    write!(
        body,
        r#"<rect width="{width}" height="{height}" fill="url(#halo)"/>"#
    )
    .ok();
}

/// The mountains melt into the background: it is painted over them where they are weak.
fn fade(defs: &mut String, body: &mut String, spec: &PictureSpec) {
    let (width, height) = spec.size;
    defs.push_str(r#"<linearGradient id="fade" x2="0" y2="1">"#);
    for (at, strength) in spec.composition.fade {
        write!(
            defs,
            r#"<stop offset="{at}" stop-color="{}" stop-opacity="{:.3}"/>"#,
            ink(spec.background),
            1. - strength
        )
        .ok();
    }
    defs.push_str("</linearGradient>");
    write!(
        body,
        r#"<rect width="{width}" height="{height}" fill="url(#fade)"/>"#
    )
    .ok();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::landscape::Composition;

    fn spec(scene: LandscapeScene, period: DayPeriod) -> PictureSpec {
        PictureSpec {
            scene,
            period,
            dark: false,
            background: 0xffffff,
            size: (1240., 344.),
            scale: 2.,
            composition: Composition {
                fade: &[(0., 1.), (1., 0.)],
                halo: None,
                opacity: 1.,
                wooded: false,
            },
        }
    }

    #[test]
    fn the_picture_is_as_large_as_asked() {
        let svg = picture_svg(&spec(LandscapeScene::Alps, DayPeriod::Day));
        assert!(svg.contains(r#"width="2480" height="688" viewBox="0 0 1240 344""#));
    }

    #[test]
    fn the_sun_the_stars_and_the_water_come_with_their_scenes() {
        let day = picture_svg(&spec(LandscapeScene::Alps, DayPeriod::Day));
        assert!(!day.contains("<circle") && !day.contains("#lake"));
        let night = picture_svg(&spec(LandscapeScene::Fuji, DayPeriod::Night));
        // 120 stars, the glow and the moon.
        assert_eq!(night.matches("<circle").count(), 122);
        assert!(night.contains("#lake"));
        // Fuji has its pale sun by day too.
        let fuji = picture_svg(&spec(LandscapeScene::Fuji, DayPeriod::Day));
        assert_eq!(fuji.matches("<circle").count(), 1);
    }

    #[test]
    fn the_sun_stays_behind_the_mountains() {
        let evening = picture_svg(&spec(LandscapeScene::Alps, DayPeriod::Evening));
        let cover = evening.find(r#"fill="url(#air)""#).unwrap();
        assert!(evening.rfind("<circle").unwrap() < cover);
        assert!(cover < evening.find(r#"<g id="land">"#).unwrap());
        // The cover is solid: the same sky, without the sun.
        let air = evening.split(r#"id="air""#).nth(1).unwrap();
        let air = &air[..air.find("</linearGradient>").unwrap()];
        assert!(!air.contains("stop-opacity"));
        // Without a sun there is nothing to cover.
        assert!(!picture_svg(&spec(LandscapeScene::Alps, DayPeriod::Day)).contains("#air"));
    }

    #[test]
    fn red_and_blue_change_places() {
        assert_eq!(ink(0x112233), "#332211");
    }
}
