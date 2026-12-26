use crate::Placement;

/// Preview target computed while stretching the floating thumbnail by its bottom-left corner.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StretchTarget {
    pub placement: Placement,
    pub side_fraction: f32,
    pub top_fraction: f32,
}
