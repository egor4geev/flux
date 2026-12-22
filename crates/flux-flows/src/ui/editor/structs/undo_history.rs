use flux_flow::Flow;

/// Per-flow bounded Undo / Redo snapshot stack.
#[derive(Default)]
pub(in crate::ui) struct UndoHistory {
    pub(in crate::ui::editor) past: Vec<Flow>,
    pub(in crate::ui::editor) future: Vec<Flow>,
}
