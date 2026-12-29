use std::time::Instant;

use flux_base::motion;
use gpui::{Bounds, Pixels, Window, point, px, size};

use crate::ui::gallery::enums::preview_motion::PreviewMotion;
use crate::ui::gallery::structs::gallery_motion::GalleryMotion;

const SLIDE_OFFSET: f32 = 54.;

impl GalleryMotion {
    pub(in crate::ui::gallery) fn reset_wall(&mut self) {
        self.visible.clear();
        self.origins.clear();
        self.zoom_since = None;
    }

    pub(in crate::ui::gallery) fn resize(&mut self) {
        if motion::enabled() && !self.visible.is_empty() {
            // Retarget from the last painted geometry, including an interrupted resize.
            std::mem::swap(&mut self.visible, &mut self.origins);
            self.visible.clear();
            self.zoom_since = Some(Instant::now());
        }
    }

    pub(in crate::ui::gallery) fn open(&mut self, index: usize, id: &str, previous: Option<usize>) {
        if !motion::enabled() {
            self.finish();
            return;
        }
        let reversing = self.leaving_id() == Some(id);
        self.transition = match previous {
            Some(old) if old != index => PreviewMotion::Sliding {
                direction: if old < index { 1. } else { -1. },
            },
            Some(_) => return,
            None => PreviewMotion::Opening {
                from: if reversing {
                    self.preview
                } else {
                    self.visible.get(&index).copied()
                },
                opacity: if reversing { self.chrome() } else { 0. },
            },
        };
        self.since = Some(Instant::now());
        self.progress = 0.;
    }

    pub(in crate::ui::gallery) fn close(&mut self, id: String, index: Option<usize>) {
        if !motion::enabled() {
            self.finish();
            return;
        }
        self.transition = PreviewMotion::Closing {
            id,
            to_card: index.is_some_and(|i| self.visible.contains_key(&i)),
            from: self.preview,
            opacity: self.chrome(),
        };
        self.since = Some(Instant::now());
        self.progress = 0.;
    }

    pub(in crate::ui::gallery) fn finish(&mut self) {
        self.transition = PreviewMotion::Still;
        self.since = None;
        self.preview = None;
    }

    pub(in crate::ui::gallery) fn leaving_id(&self) -> Option<&str> {
        match &self.transition {
            PreviewMotion::Closing { id, .. } => Some(id),
            _ => None,
        }
    }

    pub(in crate::ui::gallery) fn begin_frame(&mut self, window: &Window) {
        self.visible.clear();
        if let Some(since) = self.zoom_since {
            self.zoom = motion::animate(since, motion::SMOOTH, window);
            if self.zoom >= 1. {
                self.zoom_since = None;
                self.origins.clear();
            }
        }
        if let Some(since) = self.since {
            let curve = match self.transition {
                PreviewMotion::Opening { .. } => motion::POP,
                PreviewMotion::Sliding { .. } => motion::SMOOTH,
                PreviewMotion::Closing { .. } => motion::Curve::spring(0.22, 1.),
                PreviewMotion::Still => return,
            };
            let (progress, done) = curve.at(since.elapsed());
            if done {
                self.finish();
            } else {
                self.progress = progress;
                window.request_animation_frame();
            }
        }
    }

    pub(in crate::ui::gallery) fn chrome(&self) -> f32 {
        match self.transition {
            PreviewMotion::Opening { opacity, .. } => {
                motion::lerp(opacity, 1., self.progress.min(1.))
            }
            PreviewMotion::Closing { opacity, .. } => opacity * (1. - self.progress),
            _ => 1.,
        }
    }

    pub(in crate::ui::gallery) fn slide(&self) -> Option<(f32, f32)> {
        match self.transition {
            PreviewMotion::Sliding { direction } => Some((direction * SLIDE_OFFSET, self.progress)),
            _ => None,
        }
    }

    pub(in crate::ui::gallery) fn card_opacity(&self) -> f32 {
        match self.transition {
            PreviewMotion::Opening { from: None, .. } => self.chrome(),
            PreviewMotion::Sliding { .. } => self.progress,
            PreviewMotion::Closing { to_card: true, .. } => motion::lerp(1., 0.92, self.progress),
            PreviewMotion::Closing { .. } => 1. - self.progress,
            _ => 1.,
        }
    }

    pub(in crate::ui::gallery) fn place(
        &mut self,
        index: usize,
        bounds: Bounds<Pixels>,
        viewer: bool,
    ) -> Bounds<Pixels> {
        if !viewer {
            let current = match self.origins.get(&index) {
                Some(origin) => interpolate(*origin, bounds, self.zoom),
                None => bounds,
            };
            self.visible.insert(index, current);
            return current;
        }
        let current = match self.transition {
            PreviewMotion::Opening {
                from: Some(from), ..
            } => interpolate(from, bounds, self.progress),
            PreviewMotion::Closing { from, .. } => {
                let to = self.visible.get(&index).copied().unwrap_or(bounds);
                interpolate(from.unwrap_or(bounds), to, self.progress)
            }
            PreviewMotion::Sliding { direction } => {
                let t = 1. - self.progress;
                let center = bounds.center() + point(px(direction * SLIDE_OFFSET * t), px(0.));
                Bounds::centered_at(center, bounds.size.map(|v| v * (1. - 0.05 * t)))
            }
            _ => bounds,
        };
        self.preview = Some(current);
        current
    }
}

fn interpolate(a: Bounds<Pixels>, b: Bounds<Pixels>, t: f32) -> Bounds<Pixels> {
    let center = a.center() + (b.center() - a.center()) * t;
    let width = a.size.width + (b.size.width - a.size.width) * t;
    let height = a.size.height + (b.size.height - a.size.height) * t;
    Bounds::centered_at(center, size(width, height))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(x: f32, y: f32, w: f32) -> Bounds<Pixels> {
        Bounds::new(point(px(x), px(y)), size(px(w), px(w * 0.6)))
    }

    fn assert_near(actual: Bounds<Pixels>, expected: Bounds<Pixels>) {
        for delta in [
            actual.left() - expected.left(),
            actual.top() - expected.top(),
            actual.right() - expected.right(),
            actual.bottom() - expected.bottom(),
        ] {
            assert!(delta.abs() < px(0.001), "{actual:?} != {expected:?}");
        }
    }

    #[test]
    fn closing_reverses_an_opening_from_the_last_painted_frame() {
        let thumb = rect(40., 70., 200.);
        let stage = rect(140., 100., 800.);
        let mut state = GalleryMotion {
            transition: PreviewMotion::Opening {
                from: Some(thumb),
                opacity: 0.,
            },
            progress: 0.5,
            ..Default::default()
        };
        let frame = state.place(0, stage, true);
        assert_near(frame, rect(90., 85., 500.));
        state.transition = PreviewMotion::Closing {
            id: "board".into(),
            to_card: true,
            from: state.preview,
            opacity: state.chrome(),
        };
        state.progress = 0.;
        assert_near(state.place(0, stage, true), frame);
        assert_eq!(state.chrome(), 0.5);
        let moved = rect(280., 160., 300.);
        state.place(0, moved, false);
        state.progress = 1.;
        assert_near(state.place(0, stage, true), moved);
        assert_eq!(state.chrome(), 0.);
        state.finish();
        assert_eq!(state.leaving_id(), None);
        assert!(state.since.is_none());
    }

    #[test]
    fn slide_follows_direction_and_lands_at_the_real_layout_bounds() {
        let stage = rect(140., 100., 800.);
        for direction in [-1., 1.] {
            let mut state = GalleryMotion {
                transition: PreviewMotion::Sliding { direction },
                ..Default::default()
            };
            let start = state.place(2, stage, true);
            assert_eq!(start.center().x, stage.center().x + px(direction * 54.));
            assert_eq!(state.card_opacity(), 0.);
            state.progress = 1.;
            assert_near(state.place(2, stage, true), stage);
            assert_eq!(state.card_opacity(), 1.);
        }
    }

    #[test]
    fn zoom_only_moves_previously_visible_cards_and_discards_stale_indices() {
        let mut state = GalleryMotion {
            zoom: 0.5,
            ..Default::default()
        };
        state.origins.insert(7, rect(30., 10., 200.));
        let target = rect(50., 70., 400.);
        assert_near(state.place(7, target, false), rect(40., 40., 300.));
        assert_near(state.place(8, target, false), target);
        state.reset_wall();
        assert_near(state.place(7, target, false), target);
        assert!(state.zoom_since.is_none());
    }
}
