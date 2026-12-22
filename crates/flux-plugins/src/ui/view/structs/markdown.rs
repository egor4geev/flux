use gpui::Task;

use crate::base::markdown::Block;

pub(in crate::ui::view) struct Markdown {
    pub(in crate::ui::view) source: String,
    pub(in crate::ui::view) blocks: Vec<Block>,
    pub(in crate::ui::view) _highlight: Task<()>,
}
