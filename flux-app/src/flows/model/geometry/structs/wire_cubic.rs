use crate::flows::model::geometry::Pt;

/// Horizontal S-curve cubic Bezier wire between an output port (`p0`) and input port (`p3`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct WireCubic {
    pub p0: Pt,
    pub c1: Pt,
    pub c2: Pt,
    pub p3: Pt,
}
