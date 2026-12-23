use std::time::Duration;

use gpui::{Bounds, Context, Pixels, Window, canvas, point, prelude::*, px};

use crate::ui::landscape::Flock;

/// How often the birds move: slow and small, they need no more.
const TICK: Duration = Duration::from_millis(66);
/// From one side of their way to the other, and from one beat of the wings to the next.
const DRIFT: f32 = 38.;
const BEAT: f32 = 2.5;

/// The birds of the flock: `(x, y, size, the beat's delay)` on a sheet 90 by 36.
const BIRDS: [(f32, f32, f32, f32); 3] = [
    (10., 11., 1., 0.),
    (43., 7., 0.76, 0.8),
    (69., 24., 0.58, 0.4),
];
const SHEET_WIDTH: f32 = 90.;

impl Flock {
    pub fn new() -> Self {
        Self {
            color: gpui::transparent_black(),
            place: (0., 0.),
            moving: false,
            flown: Duration::ZERO,
            ticks: None,
        }
    }

    /// Lets the birds fly or stop where they are.
    pub fn set_moving(&mut self, moving: bool, cx: &mut Context<Self>) {
        if self.moving == moving {
            return;
        }
        self.moving = moving;
        self.ticks = moving.then(|| {
            cx.spawn(async move |this, cx| {
                loop {
                    cx.background_executor().timer(TICK).await;
                    let flown = this.update(cx, |this, cx| {
                        this.flown += TICK;
                        cx.notify();
                    });
                    if flown.is_err() {
                        return;
                    }
                }
            })
        });
    }
}

impl Render for Flock {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let (color, place, flown) = (self.color, self.place, self.flown.as_secs_f32());
        canvas(
            |_, _, _| (),
            move |bounds: Bounds<Pixels>, _, window, _| {
                let width = f32::from(bounds.size.width);
                let scale = (width * 0.06).clamp(46., 110.) / SHEET_WIDTH;
                let way = ease(there_and_back(flown / DRIFT));
                let left = width * (place.0 - 0.03 + 0.15 * way);
                let top = f32::from(bounds.size.height) * place.1 + 2. - 10. * way;
                for (x, y, size, delay) in BIRDS {
                    let wings = wings(there_and_back((flown + delay) / BEAT));
                    let size = size * scale;
                    let at = |dx: f32, dy: f32| {
                        bounds.origin
                            + point(
                                px(left + x * scale + dx * size),
                                px(top + y * scale + dy * size * wings),
                            )
                    };
                    let mut path = gpui::PathBuilder::stroke(px(1.45 * size));
                    path.move_to(at(-9., -3.));
                    path.curve_to(at(0., 1.), at(-3., -3.));
                    path.curve_to(at(10., -4.), at(4., -4.));
                    if let Ok(path) = path.build() {
                        window.paint_path(path, color);
                    }
                }
            },
        )
        .size_full()
    }
}

/// A way there and back: 0 → 1 → 0 with every two turns.
fn there_and_back(turns: f32) -> f32 {
    let turn = turns.rem_euclid(2.);
    if turn > 1. { 2. - turn } else { turn }
}

fn ease(way: f32) -> f32 {
    way * way * (3. - 2. * way)
}

/// How open the wings are through a beat: they glide, then beat once.
fn wings(beat: f32) -> f32 {
    let between = |from: f32, to: f32, start: f32, end: f32| {
        from + (to - from) * ease((beat - start) / (end - start))
    };
    match beat {
        ..0.55 => 0.9,
        0.55..0.72 => between(0.9, -0.38, 0.55, 0.72),
        0.72..0.88 => between(-0.38, 1., 0.72, 0.88),
        _ => 1.,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_flight_has_no_jumps() {
        for step in 0..2000 {
            let at = step as f32 / 500.;
            let near = |one: f32, two: f32| (one - two).abs() < 0.05;
            assert!(near(there_and_back(at), there_and_back(at + 0.002)));
            let beat = there_and_back(at);
            assert!(near(wings(beat), wings((beat + 0.002).min(1.))));
        }
    }
}
