use crate::base::model::markdown::{Block, BlockParser, Open, join_lines, parse_inline};

impl BlockParser<'_> {
    /// Ends the block being collected.
    pub(in crate::base::model::markdown) fn close(&mut self) {
        match std::mem::take(&mut self.open) {
            Open::None => {}
            Open::Paragraph(lines) => self
                .blocks
                .push(Block::Paragraph(parse_inline(&join_lines(&lines)))),
            Open::Item {
                depth,
                marker,
                lines,
            } => self.blocks.push(Block::Item {
                depth,
                marker,
                spans: parse_inline(&join_lines(&lines)),
            }),
            Open::Quote(lines) => self
                .blocks
                .push(Block::Quote(parse_inline(&join_lines(&lines)))),
        }
    }
}
