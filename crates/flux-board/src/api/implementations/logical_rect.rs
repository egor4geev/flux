use gpui::{Bounds, Pixels};

use crate::api::LogicalRect;

impl LogicalRect {
    /// Converts gpui window-space `Bounds<Pixels>` into logical pixel coordinates.
    pub fn from_gpui(bounds: Bounds<Pixels>) -> Self {
        Self {
            x: f32::from(bounds.origin.x),
            y: f32::from(bounds.origin.y),
            width: f32::from(bounds.size.width).max(0.),
            height: f32::from(bounds.size.height).max(0.),
        }
    }

    pub fn is_empty(self) -> bool {
        self.width < 1. || self.height < 1.
    }

    pub fn size_u32(self) -> (u32, u32) {
        (
            self.width.round().max(1.) as u32,
            self.height.round().max(1.) as u32,
        )
    }

    /// True when two rects agree within 0.5 logical px on every edge (avoids subpixel churn).
    pub fn approx_eq(self, other: Self) -> bool {
        (self.x - other.x).abs() < 0.5
            && (self.y - other.y).abs() < 0.5
            && (self.width - other.width).abs() < 0.5
            && (self.height - other.height).abs() < 0.5
    }
}
