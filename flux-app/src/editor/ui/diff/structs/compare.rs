use crate::editor::api::DiffSide;
use crate::editor::ui::diff::RightState;

/// What a comparison compares, and how its right side is doing.
pub(in crate::editor::ui::diff) struct Compare {
    pub(in crate::editor::ui::diff) repo: usize,
    pub(in crate::editor::ui::diff) left: DiffSide,
    pub(in crate::editor::ui::diff) right: DiffSide,
    pub(in crate::editor::ui::diff) right_state: RightState,
}
