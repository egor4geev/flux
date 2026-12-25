use gpui::Hsla;

use crate::view::geometry::WireCubic;

/// The wire being drawn from an output to the pointer.
#[derive(Clone, Copy)]
pub(in crate::ui::canvas) struct DrawnWire {
    pub(in crate::ui::canvas) cubic: WireCubic,
    pub(in crate::ui::canvas) color: Hsla,
}
