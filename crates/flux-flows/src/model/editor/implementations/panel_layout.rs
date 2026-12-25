use crate::model::editor::PanelLayout;

const LEFT_WIDTH: f32 = 268.;
const LEFT_WIDTH_NARROW: f32 = 236.;
const RIGHT_WIDTH: f32 = 328.;

/// Up to this width the open right island takes the place of the left one.
const ONE_SIDE: f32 = 1060.;
/// Up to this width the right island lies over the canvas.
const RIGHT_OVER: f32 = 760.;
/// Up to this width the left island does too.
const LEFT_OVER: f32 = 620.;

/// The Pulse shows the runs beside the approvals from this width of the center.
const PULSE_COLUMNS: f32 = 600.;
/// The canvas keeps at least this height, its header included, whatever the Pulse is dragged to.
const STAGE_MIN_HEIGHT: f32 = 200.;
const PULSE_MIN_HEIGHT: f32 = 120.;

impl PanelLayout {
    pub(crate) fn new(width: f32, gap: f32, left_open: bool, right_open: bool) -> Self {
        let narrow = width <= ONE_SIDE;
        let left = left_open && !(narrow && right_open);
        let left_width = if narrow {
            LEFT_WIDTH_NARROW
        } else {
            LEFT_WIDTH
        };
        let left_over = width <= LEFT_OVER;
        let right_over = width <= RIGHT_OVER;
        let right_width = if right_over {
            RIGHT_WIDTH.min(width * 0.88)
        } else {
            RIGHT_WIDTH
        };
        let beside = |shown: bool, over: bool, width: f32| {
            if shown && !over { width + gap } else { 0. }
        };
        Self {
            left,
            left_width,
            left_over,
            right: right_open,
            right_width,
            right_over,
            center_width: (width
                - beside(left, left_over, left_width)
                - beside(right_open, right_over, right_width))
            .max(0.),
        }
    }

    pub(crate) fn pulse_has_columns(self) -> bool {
        self.center_width >= PULSE_COLUMNS
    }
}

/// The Pulse's height in a center `height` tall: the one it was dragged to, or a third of it.
pub(crate) fn pulse_height(chosen: Option<f32>, height: f32) -> f32 {
    let wanted = chosen.unwrap_or_else(|| (height * 0.33).round().clamp(172., 264.));
    wanted.min(height - STAGE_MIN_HEIGHT).max(PULSE_MIN_HEIGHT)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wide_window_shows_both_islands_beside_the_canvas() {
        let layout = PanelLayout::new(1190., 9., true, true);
        assert!(layout.left && layout.right && !layout.left_over && !layout.right_over);
        assert_eq!(layout.center_width, 1190. - 277. - 337.);
        assert!(!layout.pulse_has_columns());
        assert!(PanelLayout::new(1190., 9., true, false).pulse_has_columns());
    }

    #[test]
    fn a_narrow_window_shows_one_side_island_at_a_time() {
        let layout = PanelLayout::new(1000., 9., true, true);
        assert!(!layout.left && layout.right);
        let list = PanelLayout::new(1000., 9., true, false);
        assert!(list.left);
        assert_eq!(list.left_width, 236.);
    }

    #[test]
    fn the_narrowest_window_lays_them_over_the_canvas() {
        let layout = PanelLayout::new(360., 9., true, true);
        assert!(layout.right_over && layout.left_over);
        assert_eq!(layout.center_width, 360.);
        assert!(layout.right_width < 328.);
        assert_eq!(PanelLayout::new(700., 9., false, true).center_width, 700.);
    }

    #[test]
    fn the_pulse_never_takes_the_whole_center() {
        assert_eq!(pulse_height(None, 900.), 264.);
        assert_eq!(pulse_height(None, 600.), 198.);
        assert_eq!(pulse_height(Some(800.), 600.), 400.);
        assert_eq!(pulse_height(Some(20.), 600.), 120.);
        assert_eq!(pulse_height(None, 250.), 120.);
    }
}
