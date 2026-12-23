use crate::model::landscape::DetailInk;

/// A patch of snow or rock on a ridge.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::model::landscape) struct RidgeDetail {
    /// SVG path data.
    pub path: String,
    pub ink: DetailInk,
    pub opacity: f32,
}
