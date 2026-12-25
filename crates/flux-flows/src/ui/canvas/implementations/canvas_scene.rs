use gpui::{
    Bounds, Corners, Hsla, Path, PathBuilder, Pixels, Point, Window, fill, point, px, quad, size,
};

use crate::ui::canvas::{CanvasScene, DrawnWire, PaintedWire, PaintedZone};
use crate::view::geometry::{Pt, WireCubic};
use flux_base::theme::UiColors;

/// The distance between the grid's dots at 100 %.
const GRID_STEP: f32 = 22.;
/// Dots closer than this on the screen merge into noise and cost a quad each: the grid gets sparser.
const MIN_GRID_STEP: f32 = 15.;
/// The points a wire is cut into for moving dashes.
const DASH_SAMPLES: usize = 48;

impl CanvasScene {
    /// Paints the grid, the groups and the wires inside `bounds`.
    pub(super) fn paint(&self, bounds: Bounds<Pixels>, window: &mut Window) {
        if bounds.size.width <= px(1.) || bounds.size.height <= px(1.) {
            return;
        }
        self.paint_grid(bounds, window);
        for zone in &self.zones {
            self.paint_zone(zone, bounds, window);
        }
        for wire in &self.wires {
            self.paint_wire(wire, bounds.origin, window);
        }
        if let Some(wire) = &self.drawn_wire {
            self.paint_drawn_wire(wire, bounds.origin, window);
        }
    }

    fn paint_grid(&self, bounds: Bounds<Pixels>, window: &mut Window) {
        let mut step = GRID_STEP * self.camera.zoom.max(0.05);
        while step < MIN_GRID_STEP {
            step *= 2.;
        }
        let dot = size(px(2.), px(2.));
        let (width, height) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
        let mut y = self.camera.pan_y.rem_euclid(step);
        while y < height {
            let mut x = self.camera.pan_x.rem_euclid(step);
            while x < width {
                let at = bounds.origin + point(px(x - 1.), px(y - 1.));
                window.paint_quad(
                    fill(Bounds::new(at, dot), self.dots).corner_radii(Corners::all(px(1.))),
                );
                x += step;
            }
            y += step;
        }
    }

    fn paint_zone(&self, zone: &PaintedZone, bounds: Bounds<Pixels>, window: &mut Window) {
        let place = Bounds::new(
            bounds.origin + point(px(zone.rect.min_x), px(zone.rect.min_y)),
            size(px(zone.rect.width()), px(zone.rect.height())),
        );
        let border = if zone.selected {
            zone.color
        } else {
            UiColors::tint(zone.color, 0.20)
        };
        window.paint_quad(quad(
            place,
            Corners::all(px((14. * self.camera.zoom).clamp(5., 22.))),
            UiColors::tint(zone.color, 0.05),
            px(1.),
            border,
            gpui::BorderStyle::Solid,
        ));
    }

    fn paint_wire(&self, wire: &PaintedWire, origin: Point<Pixels>, window: &mut Window) {
        let zoom = self.camera.zoom;
        let width = px((wire.width * zoom).clamp(1.2, 4.5));
        let path = if wire.running {
            moving_dashes(
                &wire.cubic,
                origin,
                width,
                (7. * zoom, 6. * zoom),
                self.phase,
            )
        } else {
            curve(&wire.cubic, origin, PathBuilder::stroke(width))
        };
        if let Some(path) = path {
            window.paint_path(path, wire.color);
        }
    }

    fn paint_drawn_wire(&self, wire: &DrawnWire, origin: Point<Pixels>, window: &mut Window) {
        let zoom = self.camera.zoom;
        let dash = px((5. * zoom).max(3.));
        let stroke = PathBuilder::stroke(px((2. * zoom).clamp(1.4, 3.5))).dash_array(&[dash, dash]);
        if let Some(path) = curve(&wire.cubic, origin, stroke) {
            window.paint_path(path, wire.color);
        }
        let radius = px((4.5 * zoom).clamp(3., 7.));
        let tip = on_screen(wire.cubic.p3, origin) - point(radius, radius);
        window.paint_quad(
            fill(Bounds::new(tip, size(radius * 2., radius * 2.)), wire.color)
                .corner_radii(Corners::all(radius)),
        );
    }
}

/// The color of the grid's dots.
pub(in crate::ui::canvas) fn dots_color(ui: UiColors) -> Hsla {
    UiColors::tint(ui.foreground, 0.13)
}

fn on_screen(pt: Pt, origin: Point<Pixels>) -> Point<Pixels> {
    origin + point(px(pt.x), px(pt.y))
}

fn curve(
    cubic: &WireCubic,
    origin: Point<Pixels>,
    mut stroke: PathBuilder,
) -> Option<Path<Pixels>> {
    stroke.move_to(on_screen(cubic.p0, origin));
    stroke.cubic_bezier_to(
        on_screen(cubic.p3, origin),
        on_screen(cubic.c1, origin),
        on_screen(cubic.c2, origin),
    );
    stroke.build().ok()
}

/// The wire as dashes `(dash, gap)` long, moved along it by `phase` of a period.
fn moving_dashes(
    cubic: &WireCubic,
    origin: Point<Pixels>,
    width: Pixels,
    (dash, gap): (f32, f32),
    phase: f32,
) -> Option<Path<Pixels>> {
    let mut stroke = PathBuilder::stroke(width);
    for (from, to) in dash_segments(cubic, dash, gap, phase) {
        stroke.move_to(on_screen(from, origin));
        stroke.line_to(on_screen(to, origin));
    }
    stroke.build().ok()
}

/// The straight pieces the dashes consist of.
fn dash_segments(cubic: &WireCubic, dash: f32, gap: f32, phase: f32) -> Vec<(Pt, Pt)> {
    let period = (dash + gap).max(1.);
    let mut pieces = Vec::new();
    let mut from = cubic.p0;
    // Where the piece starts within a period; the dashes move towards the wire's end.
    let mut at = period * (1. - phase.rem_euclid(1.));
    for sample in 1..=DASH_SAMPLES {
        let end = cubic.point_at(sample as f32 / DASH_SAMPLES as f32);
        let (dx, dy) = (end.x - from.x, end.y - from.y);
        let length = dx.hypot(dy);
        let mut done = 0.;
        while done < length {
            let within = at.rem_euclid(period);
            let on = within < dash;
            let left = if on { dash - within } else { period - within };
            let next = (done + left.max(0.01)).min(length);
            if on {
                let place = |share: f32| Pt::new(from.x + dx * share, from.y + dy * share);
                pieces.push((place(done / length), place(next / length)));
            }
            at += next - done;
            done = next;
        }
        from = end;
    }
    pieces
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wire() -> WireCubic {
        WireCubic::between(Pt::new(0., 0.), Pt::new(130., 0.), 1.)
    }

    fn drawn(pieces: &[(Pt, Pt)]) -> f32 {
        pieces
            .iter()
            .map(|(a, b)| (b.x - a.x).hypot(b.y - a.y))
            .sum()
    }

    #[test]
    fn dashes_cover_their_share_of_the_wire() {
        // Ten periods of 13 points, 7 of them drawn.
        assert!((drawn(&dash_segments(&wire(), 7., 6., 0.)) - 70.).abs() < 1.);
        assert!((drawn(&dash_segments(&wire(), 7., 6., 0.4)) - 70.).abs() < 7.);
    }

    #[test]
    fn dashes_move_towards_the_end() {
        let start = |phase: f32| {
            dash_segments(&wire(), 7., 6., phase)
                .iter()
                .map(|(from, _)| from.x)
                .find(|x| *x > 0.01)
        };
        let first = dash_segments(&wire(), 7., 6., 0.)[0].0;
        assert_eq!(first, Pt::new(0., 0.));
        assert!(start(0.7).is_some_and(|x| (x - 9.1).abs() < 0.5));
    }
}
