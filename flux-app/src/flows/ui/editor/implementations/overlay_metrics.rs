use crate::base::motion;
use crate::base::settings::UiStyle;
use crate::flows::ui::editor::OverlayMetrics;
use crate::flows::view::geometry::ViewportInsets;

impl OverlayMetrics {
    #[allow(clippy::too_many_arguments)]
    pub(in crate::flows::ui) fn compute(
        viewport_w: f32,
        viewport_h: f32,
        style: UiStyle,
        left_open: bool,
        pulse_open: bool,
        inspector_open: bool,
        left_t: f32,
        pulse_t: f32,
        inspector_t: f32,
    ) -> Self {
        let margin = match style {
            UiStyle::Islands => 12.0,
            UiStyle::Flat => 0.0,
        };
        let left_w = (viewport_w * 0.34).clamp(210.0, 278.0);
        let inspector_w = (viewport_w * 0.42).clamp(248.0, 328.0);
        let pulse_h = (viewport_h * 0.34).clamp(136.0, 212.0);
        Self {
            viewport_w,
            viewport_h,
            margin,
            left_w,
            inspector_w,
            pulse_h,
            left_open,
            pulse_open,
            inspector_open,
            left_t,
            pulse_t,
            inspector_t,
        }
    }

    fn pulse_left_for(self, open_share: f32) -> f32 {
        let open_left = if self.margin > 0.0 {
            self.margin + self.left_w + 10.0
        } else {
            self.left_w
        };
        motion::lerp(self.margin, open_left, open_share.clamp(0.0, 1.0))
    }

    pub(in crate::flows::ui) fn pulse_left(self) -> f32 {
        self.pulse_left_for(self.left_t)
    }

    pub(in crate::flows::ui) fn pulse_width(self) -> f32 {
        (self.viewport_w - self.pulse_left() - self.margin).max(160.0)
    }

    /// Right inset for top-center banners (Stop-All & transient canvas notices) so they stay
    /// centered over the visible canvas band without colliding with the open right Inspector.
    pub(in crate::flows::ui) fn notice_right(self) -> f32 {
        let open_right = if self.margin > 0.0 {
            self.margin + self.inspector_w + 10.0
        } else {
            self.inspector_w
        };
        motion::lerp(self.margin, open_right, self.inspector_t.clamp(0.0, 1.0)) + 8.0
    }

    pub(in crate::flows::ui) fn canvas_fit_insets(self) -> ViewportInsets {
        let left = if self.left_open {
            self.pulse_left_for(1.0) + 18.0
        } else {
            32.0
        };
        let right = if self.inspector_open {
            self.margin + self.inspector_w + 26.0
        } else {
            32.0
        };
        let top = 62.0;
        let bottom = if self.pulse_open {
            self.margin + self.pulse_h + 62.0
        } else {
            66.0
        };
        ViewportInsets {
            left,
            right,
            top,
            bottom,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overlay_metrics_flat_has_zero_margin_and_islands_floats() {
        let islands = OverlayMetrics::compute(
            1280.0,
            800.0,
            UiStyle::Islands,
            true,
            true,
            true,
            1.0,
            1.0,
            1.0,
        );
        assert_eq!(islands.margin, 12.0);
        assert!(islands.pulse_left() > islands.left_w);

        let flat = OverlayMetrics::compute(
            1280.0,
            800.0,
            UiStyle::Flat,
            true,
            true,
            true,
            1.0,
            1.0,
            1.0,
        );
        assert_eq!(flat.margin, 0.0);
        assert_eq!(flat.pulse_left(), flat.left_w);
    }
}
