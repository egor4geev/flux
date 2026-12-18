use gpui::Task;

use crate::base::markdown::Block;

pub(in crate::plugins::ui::view) struct Markdown {
    pub(in crate::plugins::ui::view) source: String,
    pub(in crate::plugins::ui::view) blocks: Vec<Block>,
    pub(in crate::plugins::ui::view) _highlight: Task<()>,
}
