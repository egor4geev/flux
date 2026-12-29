//! Pure transition state machine and aspect-preserving geometry interpolation for
//! [`StandaloneBoard`](crate::ui::standalone::StandaloneBoard).

use std::time::Instant;

use flux_base::motion::{self, Curve};
use gpui::{Bounds, DevicePixels, ObjectFit, Pixels, Size, Window, size};

use crate::ui::standalone::enums::standalone_motion_phase::{
    StandaloneMotionPhase, TargetRectLookup,
};
use crate::ui::standalone::structs::standalone_motion::StandaloneMotion;

const BAR_SLIDE_OFFSET: f32 = 8.;
const FALLBACK_SCALE: f32 = 0.97;
const CLOSE_SPRING: Curve = Curve::spring(0.24, 1.);

impl StandaloneMotion {
    /// Begins an opening transition from an optional gallery card/preview rectangle.
    /// When Reduce Motion or Animations Off is active, lands immediately at steady state.
    pub(in crate::ui::standalone) fn start_opening(&mut self, from: Option<(Bounds<Pixels>, f32)>) {
        self.reveal_since = None;
        self.reveal_opacity = 0.;
        self.revealed_once = false;
        self.last_card.set(from);
        if !motion::enabled() {
            self.phase = StandaloneMotionPhase::Still;
            self.progress = 1.;
            self.last_chrome.set(1.);
            return;
        }
        self.phase = StandaloneMotionPhase::Opening {
            from,
            since: Instant::now(),
        };
        self.progress = 0.;
        self.last_chrome.set(0.);
    }

    /// Begins a closing transition back to `target` (live gallery card bounds) or a fade out.
    /// Returns `false` when animations are disabled so the host can drop the view immediately.
    pub(in crate::ui::standalone) fn start_closing(
        &mut self,
        fallback_stage: Option<(Bounds<Pixels>, f32)>,
        target: Option<TargetRectLookup>,
    ) -> bool {
        self.reveal_since = None;
        self.reveal_opacity = 0.;
        if !motion::enabled() {
            self.phase = StandaloneMotionPhase::Still;
            self.progress = 1.;
            return false;
        }
        let from = self.last_card.get().or(fallback_stage);
        let from_chrome = self.chrome_opacity();
        self.phase = StandaloneMotionPhase::Closing {
            from,
            from_chrome,
            target,
            since: Instant::now(),
        };
        self.progress = 0.;
        true
    }

    /// Triggers a one-shot crossfade from the static snapshot into the ready live native page.
    pub(in crate::ui::standalone) fn start_reveal(&mut self) {
        if self.revealed_once || cfg!(windows) || !motion::enabled() {
            self.revealed_once = true;
            self.reveal_since = None;
            self.reveal_opacity = 0.;
            return;
        }
        self.revealed_once = true;
        self.reveal_since = Some(Instant::now());
        self.reveal_opacity = 1.;
    }

    /// Resets per-board reveal state after navigating to a neighboring board.
    pub(in crate::ui::standalone) fn reset_for_navigation(&mut self) {
        self.reveal_since = None;
        self.reveal_opacity = 0.;
        self.revealed_once = false;
    }

    pub(in crate::ui::standalone) fn is_opening(&self) -> bool {
        matches!(self.phase, StandaloneMotionPhase::Opening { .. })
    }

    pub(in crate::ui::standalone) fn is_closing(&self) -> bool {
        matches!(self.phase, StandaloneMotionPhase::Closing { .. })
    }

    pub(in crate::ui::standalone) fn is_animating(&self) -> bool {
        !matches!(self.phase, StandaloneMotionPhase::Still)
    }

    pub(in crate::ui::standalone) fn is_card_flight(&self) -> bool {
        matches!(
            self.phase,
            StandaloneMotionPhase::Opening { from: Some(_), .. }
                | StandaloneMotionPhase::Closing { from: Some(_), .. }
        )
    }

    /// Advances active curves for the current frame. Returns `(opening_finished, closing_finished)`.
    pub(in crate::ui::standalone) fn begin_frame(&mut self, window: &Window) -> (bool, bool) {
        let mut opening_finished = false;
        let mut closing_finished = false;
        match &self.phase {
            StandaloneMotionPhase::Opening { since, .. } => {
                let (p, done) = motion::SMOOTH.at(since.elapsed());
                if done {
                    self.phase = StandaloneMotionPhase::Still;
                    self.progress = 1.;
                    self.last_card.set(None);
                    opening_finished = true;
                } else {
                    self.progress = p;
                    window.request_animation_frame();
                }
            }
            StandaloneMotionPhase::Closing { since, target, .. } => {
                let curve = if target.is_some() {
                    CLOSE_SPRING
                } else {
                    motion::EXIT
                };
                let (p, done) = curve.at(since.elapsed());
                if done {
                    self.phase = StandaloneMotionPhase::Still;
                    self.progress = 1.;
                    closing_finished = true;
                } else {
                    self.progress = p;
                    window.request_animation_frame();
                }
            }
            StandaloneMotionPhase::Still => {
                self.progress = 1.;
            }
        }
        if let Some(since) = self.reveal_since {
            let (p, done) = motion::FADE.at(since.elapsed());
            if done {
                self.reveal_since = None;
                self.reveal_opacity = 0.;
            } else {
                self.reveal_opacity = (1. - p).clamp(0., 1.);
                window.request_animation_frame();
            }
        }
        self.last_chrome.set(self.chrome_opacity());
        (opening_finished, closing_finished)
    }

    pub(in crate::ui::standalone) fn chrome_opacity(&self) -> f32 {
        match self.phase {
            StandaloneMotionPhase::Still => 1.,
            StandaloneMotionPhase::Opening { .. } => self.progress.clamp(0., 1.),
            StandaloneMotionPhase::Closing { from_chrome, .. } => {
                (from_chrome * (1. - self.progress)).clamp(0., 1.)
            }
        }
    }

    pub(in crate::ui::standalone) fn bar_offset_y(&self) -> f32 {
        match self.phase {
            StandaloneMotionPhase::Still => 0.,
            StandaloneMotionPhase::Opening { .. } => {
                -BAR_SLIDE_OFFSET * (1. - self.progress.clamp(0., 1.))
            }
            StandaloneMotionPhase::Closing { .. } => {
                -BAR_SLIDE_OFFSET * self.progress.clamp(0., 1.)
            }
        }
    }

    /// Subtle whole-view scale when opening or closing without a source/target card rectangle.
    pub(in crate::ui::standalone) fn fallback_scale(&self) -> Option<f32> {
        match self.phase {
            StandaloneMotionPhase::Opening { from: None, .. } => Some(motion::lerp(
                FALLBACK_SCALE,
                1.,
                self.progress.clamp(0., 1.),
            )),
            StandaloneMotionPhase::Closing { from: None, .. } => Some(motion::lerp(
                1.,
                FALLBACK_SCALE,
                self.progress.clamp(0., 1.),
            )),
            _ => None,
        }
    }
}

/// Linearly interpolates center and dimensions between two window-space rectangles.
pub(in crate::ui::standalone) fn interpolate_bounds(
    a: Bounds<Pixels>,
    b: Bounds<Pixels>,
    t: f32,
) -> Bounds<Pixels> {
    let center = a.center() + (b.center() - a.center()) * t;
    let width = a.size.width + (b.size.width - a.size.width) * t;
    let height = a.size.height + (b.size.height - a.size.height) * t;
    Bounds::centered_at(center, size(width, height))
}

/// Interpolates the flying card's rectangle and corner radius between `from` and `to`.
pub(in crate::ui::standalone) fn interpolate_card(
    from: Bounds<Pixels>,
    from_radius: f32,
    to: Bounds<Pixels>,
    to_radius: f32,
    t: f32,
) -> (Bounds<Pixels>, f32) {
    (
        interpolate_bounds(from, to, t),
        motion::lerp(from_radius, to_radius, t).max(0.),
    )
}

/// Interpolates the snapshot image rectangle between gallery-card `Cover` fit (`t = 0`) and
/// full-screen stage fit (`t = 1`: `Contain` for desktop, `Cover` for phone). Because both
/// endpoints preserve `img_size`'s exact aspect ratio, every intermediate `t` preserves it too.
pub(in crate::ui::standalone) fn interpolate_image_bounds(
    gallery_card: Bounds<Pixels>,
    stage_bounds: Bounds<Pixels>,
    img_size: Size<DevicePixels>,
    phone: bool,
    t: f32,
) -> Bounds<Pixels> {
    let start = ObjectFit::Cover.get_bounds(gallery_card, img_size);
    let end = if phone {
        ObjectFit::Cover.get_bounds(stage_bounds, img_size)
    } else {
        ObjectFit::Contain.get_bounds(stage_bounds, img_size)
    };
    interpolate_bounds(start, end, t)
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use super::*;
    use gpui::{DevicePixels, point, px};

    fn rect(x: f32, y: f32, w: f32, h: f32) -> Bounds<Pixels> {
        Bounds::new(point(px(x), px(y)), size(px(w), px(h)))
    }

    #[test]
    fn image_interpolation_never_distorts_aspect_ratio_for_any_board_shape() {
        let cases = [
            // Wide desktop snapshot opening from tall card into wide stage.
            (
                rect(120., 200., 220., 240.),
                rect(0., 84., 1240., 709.),
                size(DevicePixels(480), DevicePixels(320)),
                false,
            ),
            // Narrow chat-panel snapshot opening from preview into wide stage.
            (
                rect(320., 120., 500., 620.),
                rect(0., 84., 1240., 709.),
                size(DevicePixels(520), DevicePixels(680)),
                false,
            ),
            // Phone board opening from wall card into centered phone frame.
            (
                rect(400., 300., 135., 263.),
                rect(447., 102., 345., 673.),
                size(DevicePixels(220), DevicePixels(420)),
                true,
            ),
        ];

        for (from, to, img_size, phone) in cases {
            let expected_ratio = img_size.width.0 as f32 / img_size.height.0 as f32;
            for t in [0.0_f32, 0.2, 0.5, 0.8, 1.0] {
                let b = interpolate_image_bounds(from, to, img_size, phone, t);
                let ratio = f32::from(b.size.width) / f32::from(b.size.height);
                assert!(
                    (ratio - expected_ratio).abs() < 1e-3,
                    "aspect distorted at t={t}: got {ratio}, expected {expected_ratio}"
                );
            }
            let at_start = interpolate_image_bounds(from, to, img_size, phone, 0.);
            assert_eq!(at_start, ObjectFit::Cover.get_bounds(from, img_size));
            let at_end = interpolate_image_bounds(from, to, img_size, phone, 1.);
            let expected_end = if phone {
                ObjectFit::Cover.get_bounds(to, img_size)
            } else {
                ObjectFit::Contain.get_bounds(to, img_size)
            };
            assert_eq!(at_end, expected_end);
        }
    }

    #[test]
    fn closing_reverses_from_last_painted_frame_and_preserves_chrome_opacity() {
        let start = rect(80., 180., 280., 190.);
        let mid = rect(40., 132., 760., 450.);
        let mut motion = StandaloneMotion {
            phase: StandaloneMotionPhase::Opening {
                from: Some((start, 9.)),
                since: Instant::now(),
            },
            progress: 0.5,
            ..Default::default()
        };
        motion.last_card.set(Some((mid, 4.5)));
        assert!((motion.chrome_opacity() - 0.5).abs() < 1e-5);
        assert!((motion.bar_offset_y() + 4.).abs() < 1e-5);

        let target_rect = rect(140., 220., 280., 190.);
        let lookup: TargetRectLookup = Rc::new(move || Some((target_rect, 9.)));
        let started = motion.start_closing(Some((rect(0., 84., 1240., 709.), 0.)), Some(lookup));
        if flux_base::motion::enabled() {
            assert!(started);
            assert!(motion.is_closing());
            assert!((motion.chrome_opacity() - 0.5).abs() < 1e-5);
            if let StandaloneMotionPhase::Closing {
                from: Some((from_rect, from_radius)),
                ..
            } = &motion.phase
            {
                assert_eq!(*from_rect, mid);
                assert!((*from_radius - 4.5).abs() < 1e-5);
            } else {
                panic!("expected Closing phase with captured mid-flight rect");
            }
        }
    }

    #[test]
    fn card_interpolation_blends_bounds_and_corner_radius() {
        let from = rect(100., 200., 300., 200.);
        let to = rect(0., 84., 1200., 700.);
        let (mid_rect, mid_r) = interpolate_card(from, 13., to, 0., 0.5);
        assert!((f32::from(mid_rect.size.width) - 750.).abs() < 1e-3);
        assert!((f32::from(mid_rect.size.height) - 450.).abs() < 1e-3);
        assert!((mid_r - 6.5).abs() < 1e-3);
    }
}
