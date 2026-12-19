use gpui::Task;

/// Brief non-modal canvas notice (e.g. cycle rejected, block inserted, layout aligned).
pub(in crate::flows::ui::editor) struct CanvasNotice {
    pub(in crate::flows::ui::editor) text: String,
    pub(in crate::flows::ui::editor) is_error: bool,
    pub(in crate::flows::ui::editor) _clear_task: Task<()>,
}
