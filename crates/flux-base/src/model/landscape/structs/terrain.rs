use crate::model::landscape::Ridge;

/// The shape of a place, the same at any time of day.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::model::landscape) struct Terrain {
    pub ridges: Vec<Ridge>,
    /// Glints on the water: `(x, y, length, thickness)`; empty — the place has no water.
    pub glints: Vec<(f32, f32, f32, f32)>,
}
