use gpui::{Bounds, Pixels, WindowBounds, point, px, size};

use crate::project::services::state::{SavedBounds, WindowMode};

impl SavedBounds {
    pub fn from_window(bounds: WindowBounds) -> Self {
        let (frame, mode) = match bounds {
            WindowBounds::Windowed(frame) => (frame, WindowMode::Windowed),
            WindowBounds::Maximized(frame) => (frame, WindowMode::Maximized),
            WindowBounds::Fullscreen(frame) => (frame, WindowMode::Fullscreen),
        };
        Self {
            x: f32::from(frame.origin.x),
            y: f32::from(frame.origin.y),
            width: f32::from(frame.size.width),
            height: f32::from(frame.size.height),
            mode,
        }
    }

    pub fn frame(&self) -> Bounds<Pixels> {
        Bounds {
            origin: point(px(self.x), px(self.y)),
            size: size(px(self.width), px(self.height)),
        }
    }

    pub fn to_window(self) -> WindowBounds {
        let frame = self.frame();
        match self.mode {
            WindowMode::Windowed => WindowBounds::Windowed(frame),
            WindowMode::Maximized => WindowBounds::Maximized(frame),
            WindowMode::Fullscreen => WindowBounds::Fullscreen(frame),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::services::state::implementations::storage::tests::state;

    #[test]
    fn bounds_convert_to_and_from_the_window() {
        let saved = state().bounds.unwrap();
        assert_eq!(SavedBounds::from_window(saved.to_window()), saved);
        let windowed = SavedBounds {
            mode: WindowMode::Windowed,
            ..saved
        };
        assert!(matches!(windowed.to_window(), WindowBounds::Windowed(_)));
    }
}
