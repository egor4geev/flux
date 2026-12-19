/// Zoom steps of ⌘= / ⌘−, as image viewers have them.
const STEPS: &[f32] = &[
    0.05, 0.1, 0.25, 0.33, 0.5, 0.67, 0.75, 1., 1.25, 1.5, 2., 3., 4., 6., 8., 12., 16., 24., 32.,
];

pub(in crate::media::ui::image_view) const MIN_ZOOM: f32 = 0.02;

/// A zoom step goes at least this much further (a ratio): from a Fit just short of a step (67 %
/// against 0.67), the step itself would look as if the key did nothing.
const STEP_GAP: f32 = 1.05;

pub(in crate::media::ui::image_view) const MAX_ZOOM: f32 = 32.;

/// The zoom step after `scale`: the next larger one (`up`) or the next smaller one.
pub(in crate::media::ui::image_view) fn zoom_step(scale: f32, up: bool) -> f32 {
    if up {
        STEPS
            .iter()
            .copied()
            .find(|step| *step > scale * STEP_GAP)
            .unwrap_or(MAX_ZOOM)
    } else {
        STEPS
            .iter()
            .rev()
            .copied()
            .find(|step| *step < scale / STEP_GAP)
            .unwrap_or(MIN_ZOOM)
    }
}

/// The scale after ⌘ with the wheel moved `step` pixels (up — larger): about 10 % a line of a
/// mouse's wheel (20 px); a trackpad's small steps, and a touchpad pinch's on Windows, zoom as
/// little as they move. In ratio: the way back ends where it started, however it is split.
pub(in crate::media::ui::image_view) fn wheel_zoom(scale: f32, step: f32) -> f32 {
    (scale * (step / 200.).exp()).clamp(MIN_ZOOM, MAX_ZOOM)
}

/// The scale after a step of a pinch that magnifies by `delta` (0.05 — 5 % larger).
pub(in crate::media::ui::image_view) fn pinch_zoom(scale: f32, delta: f32) -> f32 {
    (scale * (1. + delta).max(0.)).clamp(MIN_ZOOM, MAX_ZOOM)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_zoom_step_always_shows() {
        // Fit at 66.9 %: 67 % would look like nothing happened.
        assert_eq!(zoom_step(0.669, true), 0.75);
        assert_eq!(zoom_step(0.75, true), 1.);
        assert_eq!(zoom_step(0.75, false), 0.67);
        assert_eq!(zoom_step(1.02, false), 0.75);
        assert_eq!(zoom_step(MAX_ZOOM, true), MAX_ZOOM);
        assert_eq!(zoom_step(MIN_ZOOM, false), MIN_ZOOM);
    }

    #[test]
    fn a_pinch_zooms_by_its_magnification_within_the_limits() {
        assert_eq!(pinch_zoom(1., 0.5), 1.5);
        assert_eq!(pinch_zoom(2., -0.25), 1.5);
        assert_eq!(pinch_zoom(MAX_ZOOM * 0.9, 0.5), MAX_ZOOM);
        assert_eq!(pinch_zoom(MIN_ZOOM * 1.1, -0.5), MIN_ZOOM);
        assert_eq!(pinch_zoom(1., -3.), MIN_ZOOM);
    }

    #[test]
    fn the_wheel_zooms_as_little_as_it_moves() {
        let close = |a: f32, b: f32| (a - b).abs() < 1e-4;
        // A mouse's line: about 10 %.
        assert!(close(wheel_zoom(1., 20.), 0.1f32.exp()));
        // A touchpad pinch's small step on Windows (Ctrl with a tenth of a line): about 1 %.
        let small = wheel_zoom(1., 2.);
        assert!(small > 1. && small < 1.011, "{small}");
        // Split finely or not, the same way zooms the same, and back to where it started.
        let fine = (0..30).fold(1., |scale, _| wheel_zoom(scale, 2.));
        assert!(close(fine, wheel_zoom(1., 60.)), "{fine}");
        assert!(close(wheel_zoom(fine, -60.), 1.));
        assert_eq!(wheel_zoom(MAX_ZOOM, 60.), MAX_ZOOM);
        assert_eq!(wheel_zoom(MIN_ZOOM, -60.), MIN_ZOOM);
    }
}
