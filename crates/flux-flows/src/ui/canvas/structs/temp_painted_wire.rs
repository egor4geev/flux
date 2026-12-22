use gpui::Hsla;

use crate::view::geometry::WireCubic;

/// Live temporary Bezier wire painted while the user drags from an output port.
#[derive(Clone, Copy)]
pub(in crate::ui::canvas) struct TempPaintedWire {
    pub(in crate::ui::canvas) cubic: WireCubic,
    pub(in crate::ui::canvas) color: Hsla,
    pub(in crate::ui::canvas) snapped: bool,
    pub(in crate::ui::canvas) invalid: bool,
}
