use crate::model::markdown::implementations::block_parsing::parse_at_depth;
use crate::model::markdown::{Block, BlockParser, CalloutKind, Open, join_lines, parse_inline};

/// Maximum nesting depth of recursive callout blocks (`> [!note]` inside `> [!note]`).
const MAX_CALLOUT_DEPTH: usize = 16;

impl BlockParser<'_> {
    /// Ends the block being collected.
    pub(in crate::model::markdown) fn close(&mut self) {
        match std::mem::take(&mut self.open) {
            Open::None => {}
            Open::Paragraph(lines) => self
                .blocks
                .push(Block::Paragraph(parse_inline(&join_lines(&lines)))),
            Open::Item {
                depth,
                marker,
                checked,
                lines,
            } => self.blocks.push(Block::Item {
                depth,
                marker,
                checked,
                spans: parse_inline(&join_lines(&lines)),
            }),
            Open::Quote(lines) => {
                if self.depth < MAX_CALLOUT_DEPTH
                    && let Some((kind, title)) = lines
                        .first()
                        .and_then(|first| CalloutKind::parse_header(first))
                {
                    let title = if title.is_empty() {
                        Vec::new()
                    } else {
                        parse_inline(title)
                    };
                    let blocks = if lines.len() > 1 {
                        parse_at_depth(&lines[1..].join("\n"), self.depth + 1)
                    } else {
                        Vec::new()
                    };
                    self.blocks.push(Block::Callout {
                        kind,
                        title,
                        blocks,
                    });
                } else {
                    self.blocks
                        .push(Block::Quote(parse_inline(&join_lines(&lines))));
                }
            }
        }
    }
}
