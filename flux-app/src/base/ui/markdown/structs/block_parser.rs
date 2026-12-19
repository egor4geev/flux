use crate::base::ui::markdown::{Block, Open};

// --- Blocks ---

#[derive(Default)]
pub(in crate::base::ui::markdown) struct BlockParser<'a> {
    pub(in crate::base::ui::markdown) blocks: Vec<Block>,
    pub(in crate::base::ui::markdown) open: Open<'a>,
}
