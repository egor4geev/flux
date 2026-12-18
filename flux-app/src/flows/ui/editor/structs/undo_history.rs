use flux_flow::Flow;

/// Per-flow bounded Undo / Redo snapshot stack.
#[derive(Default)]
pub(in crate::flows::ui) struct UndoHistory {
    pub(in crate::flows::ui::editor) past: Vec<Flow>,
    pub(in crate::flows::ui::editor) future: Vec<Flow>,
}
