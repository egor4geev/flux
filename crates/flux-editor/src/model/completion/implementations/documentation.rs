//! An item's documentation as blocks.

use flux_lsp::lsp_types::{CompletionItem, Documentation};

use flux_base::api::CodeBlock;
use flux_base::markdown::{self, Block};

/// The signature of an item: what the server says of it in a word.
pub fn signature_of(item: &CompletionItem) -> Option<&str> {
    item.detail
        .as_deref()
        .map(str::trim)
        .filter(|detail| !detail.is_empty())
}

/// The signature as code, then the documentation; code gets its syntax colors.
pub fn documentation_blocks(
    signature: Option<String>,
    documentation: Option<Documentation>,
    language: Option<std::sync::Arc<flux_syntax::Language>>,
    scopes: &[String],
) -> Vec<Block> {
    let mut blocks = match documentation {
        None => Vec::new(),
        Some(Documentation::String(text)) => markdown::plain(&text),
        Some(Documentation::MarkupContent(content)) => markdown::markup(&content),
    };
    if let Some(text) = signature {
        let code = CodeBlock {
            language: None,
            text,
            highlights: Vec::new(),
        };
        blocks.insert(0, Block::Code(code));
    }
    markdown::highlight(&mut blocks, language, scopes);
    blocks
}
