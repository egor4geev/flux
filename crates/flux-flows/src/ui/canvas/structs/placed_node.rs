use flux_flow::Node;

use crate::view::geometry::{OutputPortSpec, Pt, Rect};

/// A block with its place on the canvas, a drag under way included.
pub(in crate::ui::canvas) struct PlacedNode<'a> {
    pub(in crate::ui::canvas) node: &'a Node,
    pub(in crate::ui::canvas) pos: Pt,
    pub(in crate::ui::canvas) height: f32,
    pub(in crate::ui::canvas) ports: Vec<OutputPortSpec>,
    /// Its card on the screen.
    pub(in crate::ui::canvas) screen: Rect,
    pub(in crate::ui::canvas) visible: bool,
}
