use gpui::Task;

use crate::base::markdown::Block;

/// A code block of a message, highlighted in the background.
pub(in crate::plugins::ui::conversation::view) struct Code {
    pub(in crate::plugins::ui::conversation::view) text: String,
    pub(in crate::plugins::ui::conversation::view) blocks: Vec<Block>,
    pub(in crate::plugins::ui::conversation::view) _highlight: Task<()>,
}
