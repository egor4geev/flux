use gpui::{CursorStyle, DispatchPhase, MouseMoveEvent, Window};

use crate::editor::ui::git_gutter::GutterPaint;

impl GutterPaint {
    pub fn paint(&mut self, window: &mut Window) {
        for quad in self.quads.drain(..) {
            window.paint_quad(quad);
        }
        for (wedge, color) in self.wedges.drain(..) {
            window.paint_path(wedge, color);
        }
        for hitbox in &self.hitboxes {
            window.set_cursor_style(CursorStyle::PointingHand, hitbox);
        }
        if self.areas.is_empty() {
            return;
        }
        // The marker under the mouse is drawn wider: redraw when the mouse moves onto another one.
        let areas = std::mem::take(&mut self.areas);
        let hovered = self.hovered;
        window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, _| {
            if phase == DispatchPhase::Bubble
                && areas.iter().position(|area| area.contains(&event.position)) != hovered
            {
                window.refresh();
            }
        });
    }
}
