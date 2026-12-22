//! Code highlighted off the UI thread.

use crate::model::markdown_preview::{Doc, DocBlock, Kind};
use flux_base::markdown;

/// Highlights the document's code blocks by their fences' languages.
pub fn highlight(doc: &mut Doc, scopes: &[String]) {
    fn visit(blocks: &mut [DocBlock], scopes: &[String]) {
        for block in blocks {
            match &mut block.kind {
                Kind::Code(code) => markdown::highlight_code(code, None, scopes),
                Kind::Quote(blocks) | Kind::Alert { blocks, .. } => visit(blocks, scopes),
                _ => {}
            }
        }
    }
    visit(&mut doc.blocks, scopes);
}
