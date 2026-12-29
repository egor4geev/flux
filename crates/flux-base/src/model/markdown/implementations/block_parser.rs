use crate::model::markdown::implementations::block_parsing::{
    join_lines_preserving_breaks, parse_at_depth_with,
};
use crate::model::markdown::{Block, BlockParser, CalloutKind, Open, join_lines, parse_inline};

/// Maximum nesting depth of recursive callout blocks (`> [!note]` inside `> [!note]`).
const MAX_CALLOUT_DEPTH: usize = 16;

impl BlockParser<'_> {
    /// Ends the block being collected.
    pub(in crate::model::markdown) fn close(&mut self) {
        let join = |lines: &[&str]| {
            if self.breaks {
                join_lines_preserving_breaks(lines)
            } else {
                join_lines(lines)
            }
        };
        match std::mem::take(&mut self.open) {
            Open::None => {}
            Open::Paragraph(lines) => self
                .blocks
                .push(Block::Paragraph(parse_inline(&join(&lines)))),
            Open::Item {
                depth,
                marker,
                checked,
                lines,
            } => self.blocks.push(Block::Item {
                depth,
                marker,
                checked,
                spans: parse_inline(&join(&lines)),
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
                        parse_at_depth_with(&lines[1..].join("\n"), self.depth + 1, self.breaks)
                    } else {
                        Vec::new()
                    };
                    self.blocks.push(Block::Callout {
                        kind,
                        title,
                        blocks,
                    });
                } else {
                    self.blocks.push(Block::Quote(parse_inline(&join(&lines))));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::model::markdown::{Block, block_texts, parse, parse_with_breaks};

    #[test]
    fn parse_with_breaks_keeps_single_newlines_and_markdown_structure() {
        let input = "## Title\nLine 1\n**Line 2**\nLine 3\n\n> [!note] Heads up\n> First\n> Second\n\n- item a\n  continued";
        let plain_md = parse(input);
        let with_breaks = parse_with_breaks(input);

        // Standard parse joins soft line breaks with spaces.
        assert_eq!(block_texts(&plain_md)[1], "Line 1 Line 2 Line 3");
        // parse_with_breaks preserves single newlines while keeping Markdown blocks/spans intact.
        assert!(matches!(&with_breaks[0], Block::Heading { level: 2, .. }));
        assert_eq!(block_texts(&with_breaks)[1], "Line 1\nLine 2\nLine 3");
        assert!(matches!(&with_breaks[2], Block::Callout { .. }));
        assert_eq!(block_texts(&with_breaks)[3], "First\nSecond");
        assert_eq!(block_texts(&with_breaks)[4], "item a\ncontinued");
    }
}
