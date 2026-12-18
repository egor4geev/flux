use gpui::{App, ContentMask, CursorStyle, Pixels, Window};

use crate::editor::ui::blame::BlamePaint;

impl BlamePaint {
    pub fn paint(&mut self, line_height: Pixels, window: &mut Window, cx: &mut App) {
        let Some(bounds) = self.bounds else {
            return;
        };
        window.with_content_mask(Some(ContentMask { bounds }), |window| {
            for quad in self.quads.drain(..) {
                window.paint_quad(quad);
            }
            for (label, origin) in &self.labels {
                label.paint(*origin, line_height, window, cx).ok();
            }
        });
        if let Some(hitbox) = &self.hitbox {
            window.set_cursor_style(CursorStyle::PointingHand, hitbox);
        }
    }
}
