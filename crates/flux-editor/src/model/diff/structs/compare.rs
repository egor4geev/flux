use crate::api::DiffSide;
use crate::model::diff::RightState;

/// What a comparison compares, and how its right side is doing.
pub struct Compare {
    pub(crate) repo: usize,
    pub(crate) left: DiffSide,
    pub(crate) right: DiffSide,
    pub(crate) right_state: RightState,
}
