use std::ops::Range;

use gpui::Task;

pub(in crate::editor::ui::hover) struct Pending {
    pub(in crate::editor::ui::hover) range: Range<usize>,
    pub(in crate::editor::ui::hover) _task: Task<()>,
}
