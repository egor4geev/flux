use crate::model::landscape::RidgeDetail;

/// One line of mountains, the far ones first.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::model::landscape) struct Ridge {
    /// Heights at even steps from the left edge to the right one.
    pub heights: Vec<f32>,
    /// The pines along it, as SVG path data; empty — a bare ridge.
    pub pines: String,
    /// Snow and rock, clipped by the ridge.
    pub details: Vec<RidgeDetail>,
}
