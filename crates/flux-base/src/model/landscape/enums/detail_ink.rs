/// What a mark on a ridge is painted with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::model::landscape) enum DetailInk {
    Snow,
    /// The rock of the fourth ridge, showing through the snow of a cone.
    Rock,
}
