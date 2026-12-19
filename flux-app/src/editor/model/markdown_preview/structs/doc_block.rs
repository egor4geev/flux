use std::ops::Range;

use crate::editor::model::markdown_preview::Kind;

#[derive(Debug, Clone, PartialEq)]
pub struct DocBlock {
    /// The source lines the block comes from (0-based, the end excluded).
    pub lines: Range<usize>,
    /// Inside a centered HTML block (`<div align="center">`, `<p align="center">`).
    pub centered: bool,
    pub kind: Kind,
}
