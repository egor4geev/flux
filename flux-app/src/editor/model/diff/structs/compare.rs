use crate::editor::api::DiffSide;
use crate::editor::model::diff::RightState;

/// What a comparison compares, and how its right side is doing.
pub(in crate::editor) struct Compare {
    pub(in crate::editor) repo: usize,
    pub(in crate::editor) left: DiffSide,
    pub(in crate::editor) right: DiffSide,
    pub(in crate::editor) right_state: RightState,
}
