use gpui::Task;

/// Brief non-modal canvas notice (e.g. cycle rejected, block inserted, layout aligned).
pub(in crate::ui::editor) struct CanvasNotice {
    pub(in crate::ui::editor) text: String,
    pub(in crate::ui::editor) is_error: bool,
    pub(in crate::ui::editor) _clear_task: Task<()>,
}
