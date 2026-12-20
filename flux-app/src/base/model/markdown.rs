//! Markdown blocks, inline text, syntax highlighting and search.

/// The enums, one per file.
mod enums {
    pub(super) mod block;
    pub(super) mod open;
}
/// The structs, one per file.
mod structs {
    pub(super) mod block_parser;
    pub(super) mod html_inline;
    pub(super) mod span;
    pub(super) mod span_style;
    pub(super) mod tag;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod block_parser;
    pub(super) mod block_parsing;
    pub(super) mod code_highlighting;
    pub(super) mod html_inline;
    pub(super) mod html_tags;
    pub(super) mod inline_parsing;
    pub(super) mod search;
    pub(super) mod span;
    pub(super) mod tag;
}

pub use enums::block::Block;
use enums::open::Open;
pub(crate) use implementations::block_parsing::fence_start;
pub(crate) use implementations::block_parsing::heading_level;
pub(crate) use implementations::block_parsing::indent_width;
pub(crate) use implementations::block_parsing::is_fence_end;
pub(crate) use implementations::block_parsing::is_rule;
pub(crate) use implementations::block_parsing::join_lines;
pub(crate) use implementations::block_parsing::list_marker;
pub use implementations::block_parsing::markup;
pub use implementations::block_parsing::parse;
pub use implementations::block_parsing::plain;
pub(crate) use implementations::block_parsing::strip_indent;
pub(crate) use implementations::block_parsing::table_cells;
pub(crate) use implementations::block_parsing::table_separator;
pub use implementations::block_parsing::tidy;
#[cfg(test)]
use implementations::code_highlighting::fence_language;
pub use implementations::code_highlighting::highlight;
pub(crate) use implementations::code_highlighting::highlight_code;
pub use implementations::code_highlighting::scopes;
pub(crate) use implementations::html_tags::entity;
pub(crate) use implementations::html_tags::tag_at;
use implementations::html_tags::{decode_entities, html_inline};
use implementations::inline_parsing::inline;
pub(crate) use implementations::inline_parsing::is_web_link;
pub(crate) use implementations::inline_parsing::link;
pub(crate) use implementations::inline_parsing::link_target;
pub use implementations::inline_parsing::parse_inline;
pub use implementations::inline_parsing::parse_inline_document;
pub use implementations::search::block_texts;
pub use implementations::search::occurrences;
use structs::block_parser::BlockParser;
use structs::html_inline::HtmlInline;
pub use structs::span::Span;
pub use structs::span_style::SpanStyle;
pub(crate) use structs::tag::Tag;
