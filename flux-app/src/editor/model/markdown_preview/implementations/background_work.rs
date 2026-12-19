//! Code highlighted off the UI thread.

use crate::base::markdown;
use crate::editor::model::markdown_preview::{Doc, DocBlock, Kind};

/// Highlights the document's code blocks by their fences' languages.
pub(in crate::editor) fn highlight(doc: &mut Doc, scopes: &[String]) {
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
