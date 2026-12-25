use gpui::{App, Bounds, ContentMask, CursorStyle, Pixels, Window, point};

use crate::ui::blame::BlamePaint;

impl BlamePaint {
    pub fn paint(&mut self, line_height: Pixels, window: &mut Window, cx: &mut App) {
        let Some(bounds) = self.bounds else {
            return;
        };
        window.with_content_mask(Some(ContentMask { bounds }), |window| {
            for quad in self.quads.drain(..) {
                window.paint_quad(quad);
            }
            for (label, origin, right) in &self.labels {
                let room = Bounds::from_corners(
                    point(origin.x, bounds.top()),
                    point(*right, bounds.bottom()),
                );
                window.with_content_mask(Some(ContentMask { bounds: room }), |window| {
                    label.paint(*origin, line_height, window, cx).ok();
                });
            }
        });
        if let Some(hitbox) = &self.hitbox {
            window.set_cursor_style(CursorStyle::PointingHand, hitbox);
        }
    }
}
