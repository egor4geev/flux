use crate::base::model::markdown::{Block, Open};

// --- Blocks ---

#[derive(Default)]
pub(in crate::base::model::markdown) struct BlockParser<'a> {
    pub(in crate::base::model::markdown) blocks: Vec<Block>,
    pub(in crate::base::model::markdown) open: Open<'a>,
}
