use gpui::Hsla;

use crate::ui::canvas::{DrawnWire, PaintedWire, PaintedZone};
use crate::view::geometry::CanvasCamera;

/// What is painted under the blocks.
pub(in crate::ui::canvas) struct CanvasScene {
    pub(in crate::ui::canvas) camera: CanvasCamera,
    pub(in crate::ui::canvas) dots: Hsla,
    pub(in crate::ui::canvas) zones: Vec<PaintedZone>,
    pub(in crate::ui::canvas) wires: Vec<PaintedWire>,
    pub(in crate::ui::canvas) drawn_wire: Option<DrawnWire>,
    /// How far the dashes of a running wire have moved, 0–1 of a dash with its gap.
    pub(in crate::ui::canvas) phase: f32,
}
