//! The shapes of breakpoints: in the gutter, and wherever else a breakpoint is shown.

use std::f32::consts::SQRT_2;

use flux_base::theme::{self, UiColors};
use gpui::prelude::*;
use gpui::{
    App, Bounds, Div, FontWeight, Hsla, Path, PathBuilder, Pixels, Point, TextRun, Window, canvas,
    div, fill, font, point, px, quad, size, transparent_black,
};

use crate::api::BreakpointSign;

/// The box of a sign: the largest one with its halo.
const BOX: f32 = 16.;

const DOT: f32 = 10.;

/// With the question mark in it.
const WIDE_DOT: f32 = 12.;

const DIAMOND: f32 = 9.;

/// How round the corners of the diamond are.
const DIAMOND_CORNER: f32 = 2.;

/// The shadow of the breakpoint a click would set.
const GHOST: f32 = 9.;

const HALO: f32 = 2.;

const HALO_ALPHA: f32 = 0.2;

const RING: f32 = 1.6;

/// How opaque a breakpoint is when it is turned off, when all are muted, and when it isn't set yet. The
/// ring of one that is off is thin: any paler, it isn't seen on a light background.
const OFF: f32 = 0.72;

const MUTED: f32 = 0.45;

const SHADOW: f32 = 0.35;

/// The sign of a breakpoint, `scale` times as large as beside 13 px code.
pub fn sign(sign: BreakpointSign, muted: bool, scale: f32, ui: UiColors) -> Div {
    let opacity = match (sign, muted) {
        (_, true) => MUTED,
        (BreakpointSign::Off, false) => OFF,
        _ => 1.,
    };
    holder(scale).opacity(opacity).child(
        canvas(
            |_, _, _| (),
            move |bounds, _, window, cx| paint(sign, bounds.center(), scale, ui, window, cx),
        )
        .size_full(),
    )
}

/// The breakpoint a click would set.
pub(in crate::ui::breakpoints) fn ghost(scale: f32, ui: UiColors) -> Div {
    holder(scale).opacity(SHADOW).child(
        div()
            .size(px(GHOST * scale))
            .rounded_full()
            .bg(UiColors::tint(ui.red, 1.)),
    )
}

fn holder(scale: f32) -> Div {
    div()
        .flex_none()
        .size(px(BOX * scale))
        .flex()
        .items_center()
        .justify_center()
}

fn paint(
    sign: BreakpointSign,
    center: Point<Pixels>,
    scale: f32,
    ui: UiColors,
    window: &mut Window,
    cx: &mut App,
) {
    let circle = |across: f32, color: Hsla| {
        let across = px(across * scale);
        let corner = point(center.x - across / 2., center.y - across / 2.);
        fill(Bounds::new(corner, size(across, across)), color).corner_radii(across / 2.)
    };
    match sign {
        BreakpointSign::Plain | BreakpointSign::Conditional => {
            let asks = sign == BreakpointSign::Conditional;
            let across = if asks { WIDE_DOT } else { DOT };
            window.paint_quad(circle(
                across + HALO * 2.,
                UiColors::tint(ui.red, HALO_ALPHA),
            ));
            window.paint_quad(circle(across, ui.red));
            if asks {
                question_mark(center, scale, ui, window, cx);
            }
        }
        BreakpointSign::Message => {
            let halo = UiColors::tint(ui.amber, HALO_ALPHA);
            for (side, color) in [(DIAMOND + HALO * 2., halo), (DIAMOND, ui.amber)] {
                if let Some(path) = diamond(center, side * scale, DIAMOND_CORNER * scale) {
                    window.paint_path(path, color);
                }
            }
        }
        BreakpointSign::Off | BreakpointSign::Refused => {
            let across = px(DOT * scale);
            let corner = point(center.x - across / 2., center.y - across / 2.);
            window.paint_quad(quad(
                Bounds::new(corner, size(across, across)),
                across / 2.,
                transparent_black(),
                px(RING * scale),
                ui.red,
                Default::default(),
            ));
        }
    }
}

fn question_mark(
    center: Point<Pixels>,
    scale: f32,
    ui: UiColors,
    window: &mut Window,
    cx: &mut App,
) {
    let mut font = font(theme::ui_font());
    font.weight = FontWeight::BOLD;
    let run = TextRun {
        len: 1,
        font,
        color: ui.label_on(ui.red),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let mark = window
        .text_system()
        .shape_line("?".into(), px(9. * scale), &[run], None);
    let height = px(WIDE_DOT * scale);
    let origin = point(center.x - mark.width / 2., center.y - height / 2.);
    mark.paint(origin, height, window, cx).ok();
}

/// A square `side` wide on its corner.
fn diamond(center: Point<Pixels>, side: f32, corner: f32) -> Option<Path<Pixels>> {
    let reach = side / SQRT_2;
    let cut = corner / SQRT_2;
    let at = |x: f32, y: f32| point(center.x + px(x), center.y + px(y));
    // Each corner: from the side before it, around, to the side after it.
    let corners = [
        [at(-cut, cut - reach), at(0., -reach), at(cut, cut - reach)],
        [at(reach - cut, -cut), at(reach, 0.), at(reach - cut, cut)],
        [at(cut, reach - cut), at(0., reach), at(-cut, reach - cut)],
        [at(cut - reach, cut), at(-reach, 0.), at(cut - reach, -cut)],
    ];
    let mut path = PathBuilder::fill();
    path.move_to(corners[0][0]);
    for [from, corner, to] in corners {
        path.line_to(from);
        path.curve_to(to, corner);
    }
    path.close();
    path.build().ok()
}
