//! An item's documentation as blocks.

use flux_lsp::lsp_types::Documentation;

use flux_base::markdown::{self, Block};

// --- Documentation ---

pub fn documentation_blocks(
    documentation: Option<Documentation>,
    language: Option<std::sync::Arc<flux_syntax::Language>>,
    scopes: &[String],
) -> Vec<Block> {
    let mut blocks = match documentation {
        None => Vec::new(),
        Some(Documentation::String(text)) => markdown::plain(&text),
        Some(Documentation::MarkupContent(content)) => markdown::markup(&content),
    };
    markdown::highlight(&mut blocks, language, scopes);
    blocks
}
