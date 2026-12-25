use crate::model::geometry::{CanvasCamera, Pt, Rect, ViewportInsets};

pub(crate) const ZOOM_MIN: f32 = 0.30;

pub(crate) const ZOOM_MAX: f32 = 1.75;

pub(crate) const ZOOM_STEP: f32 = 1.12;

pub(crate) const FIT_MAX_ZOOM: f32 = 1.0;

pub(crate) const FIT_MIN_ZOOM: f32 = 0.30;

impl Default for CanvasCamera {
    fn default() -> Self {
        Self {
            pan_x: 0.0,
            pan_y: 0.0,
            zoom: 1.0,
        }
    }
}

impl CanvasCamera {
    pub fn world_to_screen(self, pt: Pt) -> Pt {
        Pt::new(self.pan_x + pt.x * self.zoom, self.pan_y + pt.y * self.zoom)
    }

    pub fn screen_to_world(self, pt: Pt) -> Pt {
        let z = self.zoom.max(0.01);
        Pt::new((pt.x - self.pan_x) / z, (pt.y - self.pan_y) / z)
    }

    pub fn world_rect_to_screen(self, rect: Rect) -> Rect {
        let tl = self.world_to_screen(Pt::new(rect.min_x, rect.min_y));
        let br = self.world_to_screen(Pt::new(rect.max_x, rect.max_y));
        Rect {
            min_x: tl.x,
            min_y: tl.y,
            max_x: br.x,
            max_y: br.y,
        }
    }

    /// Zooms to `next_zoom` (clamped) while keeping the world point under `anchor_screen` fixed.
    pub fn zoom_around(&mut self, anchor_screen: Pt, next_zoom: f32) {
        let clamped = next_zoom.clamp(ZOOM_MIN, ZOOM_MAX);
        if (clamped - self.zoom).abs() < 1e-4 {
            return;
        }
        let ratio = clamped / self.zoom.max(0.01);
        self.pan_x = anchor_screen.x - (anchor_screen.x - self.pan_x) * ratio;
        self.pan_y = anchor_screen.y - (anchor_screen.y - self.pan_y) * ratio;
        self.zoom = clamped;
    }

    /// How far to move the picture so that `block`, in screen pixels, is inside a canvas of this
    /// size with some air around it. A block larger than the canvas shows its beginning.
    pub fn shift_into(self, block: Rect, width: f32, height: f32) -> Pt {
        let axis = |start: f32, end: f32, room: f32| {
            if start < 12. || end - start > room - 24. {
                if start == 24. { 0. } else { 24. - start }
            } else if end > room - 12. {
                room - 24. - end
            } else {
                0.
            }
        };
        Pt::new(
            axis(block.min_x, block.max_x, width),
            axis(block.min_y, block.max_y, height),
        )
    }

    /// Centers and scales `content` inside `(viewport_w, viewport_h)` respecting open panels.
    pub fn fit_bounds(
        &mut self,
        content: Option<Rect>,
        viewport_w: f32,
        viewport_h: f32,
        insets: ViewportInsets,
    ) {
        let Some(bounds) = content else {
            *self = Self::default();
            return;
        };
        if viewport_w <= 1.0 || viewport_h <= 1.0 {
            return;
        }
        let avail_w = (viewport_w - insets.left - insets.right).max(160.0);
        let avail_h = (viewport_h - insets.top - insets.bottom).max(120.0);
        let content_w = bounds.width().max(1.0);
        let content_h = bounds.height().max(1.0);
        let scale = (avail_w / content_w)
            .min(avail_h / content_h)
            .clamp(FIT_MIN_ZOOM, FIT_MAX_ZOOM);
        self.zoom = scale;
        self.pan_x = insets.left + (avail_w - content_w * scale) * 0.5 - bounds.min_x * scale;
        self.pan_y = insets.top + (avail_h - content_h * scale) * 0.5 - bounds.min_y * scale;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn camera_world_screen_round_trip_and_cursor_invariant_zoom() {
        let mut cam = CanvasCamera {
            pan_x: 120.0,
            pan_y: -45.0,
            zoom: 0.85,
        };
        let world = Pt::new(340.0, 210.0);
        let screen = cam.world_to_screen(world);
        let back = cam.screen_to_world(screen);
        assert!((back.x - world.x).abs() < 1e-3);
        assert!((back.y - world.y).abs() < 1e-3);

        // Zooming around an arbitrary screen anchor must leave that anchor's world point fixed.
        let anchor = Pt::new(512.0, 300.0);
        let before = cam.screen_to_world(anchor);
        cam.zoom_around(anchor, 1.35);
        let after = cam.screen_to_world(anchor);
        assert!((after.x - before.x).abs() < 1e-3);
        assert!((after.y - before.y).abs() < 1e-3);
    }

    #[test]
    fn fit_bounds_centers_graph_within_overlay_insets() {
        let mut cam = CanvasCamera::default();
        let content = Rect::from_xywh(40.0, 60.0, 1200.0, 320.0);
        let insets = ViewportInsets {
            left: 300.0,
            right: 40.0,
            top: 64.0,
            bottom: 240.0,
        };
        cam.fit_bounds(Some(content), 1400.0, 820.0, insets);

        let screen = cam.world_rect_to_screen(content);
        assert!(screen.min_x >= insets.left - 1.0);
        assert!(screen.max_x <= 1400.0 - insets.right + 1.0);
        assert!(screen.min_y >= insets.top - 1.0);
        assert!(screen.max_y <= 820.0 - insets.bottom + 1.0);
    }

    #[test]
    fn a_block_out_of_sight_is_brought_in_by_the_least_move() {
        let camera = CanvasCamera::default();
        let shift =
            |x: f32, y: f32| camera.shift_into(Rect::from_xywh(x, y, 200., 100.), 600., 400.);
        assert_eq!(shift(50., 50.), Pt::new(0., 0.));
        assert_eq!(shift(500., 50.), Pt::new(-124., 0.));
        assert_eq!(shift(-80., -10.), Pt::new(104., 34.));
        let huge = camera.shift_into(Rect::from_xywh(-300., 50., 900., 100.), 600., 400.);
        assert_eq!(huge, Pt::new(324., 0.));
    }
}
