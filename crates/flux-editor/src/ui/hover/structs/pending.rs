use std::ops::Range;

use gpui::Task;

pub(in crate::ui::hover) struct Pending {
    pub(in crate::ui::hover) range: Range<usize>,
    pub(in crate::ui::hover) _task: Task<()>,
}
