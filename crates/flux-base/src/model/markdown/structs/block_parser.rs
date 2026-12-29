use crate::model::markdown::{Block, Open};

// --- Blocks ---

#[derive(Default)]
pub(in crate::model::markdown) struct BlockParser<'a> {
    pub(in crate::model::markdown) blocks: Vec<Block>,
    pub(in crate::model::markdown) open: Open<'a>,
    pub(in crate::model::markdown) depth: usize,
    pub(in crate::model::markdown) breaks: bool,
}
