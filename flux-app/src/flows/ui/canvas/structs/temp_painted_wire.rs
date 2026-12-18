use gpui::Hsla;

use crate::flows::view::geometry::WireCubic;

/// Live temporary Bezier wire painted while the user drags from an output port.
#[derive(Clone, Copy)]
pub(in crate::flows::ui::canvas) struct TempPaintedWire {
    pub(in crate::flows::ui::canvas) cubic: WireCubic,
    pub(in crate::flows::ui::canvas) color: Hsla,
    pub(in crate::flows::ui::canvas) snapped: bool,
    pub(in crate::flows::ui::canvas) invalid: bool,
}
