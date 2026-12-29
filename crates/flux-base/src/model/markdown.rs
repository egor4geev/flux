//! Markdown blocks, inline text, syntax highlighting and search.

/// The enums, one per file.
mod enums {
    pub(super) mod block;
    pub(super) mod callout_kind;
    pub(super) mod open;
    pub(super) mod text_color;
}
/// The structs, one per file.
mod structs {
    pub(super) mod block_parser;
    pub(super) mod html_inline;
    pub(super) mod inline_index;
    pub(super) mod needle;
    pub(super) mod span;
    pub(super) mod span_style;
    pub(super) mod tag;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod block_parser;
    pub(super) mod block_parsing;
    mod callout_kind;
    pub(super) mod clean_text;
    pub(super) mod code_highlighting;
    pub(super) mod html_inline;
    pub(super) mod html_tags;
    mod inline_index;
    pub(super) mod inline_parsing;
    mod needle;
    pub(super) mod search;
    pub(super) mod span;
    pub(super) mod tag;
    mod text_color;
}

pub use enums::block::Block;
pub use enums::callout_kind::CalloutKind;
use enums::open::Open;
pub use enums::text_color::TextColor;
pub use implementations::block_parsing::fence_start;
pub use implementations::block_parsing::heading_level;
pub use implementations::block_parsing::indent_width;
pub use implementations::block_parsing::is_fence_end;
pub use implementations::block_parsing::is_rule;
pub use implementations::block_parsing::join_lines;
pub use implementations::block_parsing::list_marker;
pub use implementations::block_parsing::markup;
pub use implementations::block_parsing::parse;
pub use implementations::block_parsing::parse_with_breaks;
pub use implementations::block_parsing::plain;
pub use implementations::block_parsing::strip_indent;
pub use implementations::block_parsing::table_cells;
pub use implementations::block_parsing::table_separator;
pub use implementations::block_parsing::task_marker;
pub use implementations::block_parsing::tidy;
pub use implementations::clean_text::plain_first_line;
pub use implementations::clean_text::plain_inline;
pub use implementations::clean_text::plain_title;
pub use implementations::clean_text::strip_flux_markup;
#[cfg(test)]
use implementations::code_highlighting::fence_language;
pub use implementations::code_highlighting::has_code;
pub use implementations::code_highlighting::highlight;
pub use implementations::code_highlighting::highlight_code;
pub use implementations::code_highlighting::scopes;
pub use implementations::html_tags::entity;
pub use implementations::html_tags::tag_at;
use implementations::html_tags::{decode_entities, html_inline};
use implementations::inline_parsing::inline_range;
pub use implementations::inline_parsing::is_web_link;
pub use implementations::inline_parsing::link;
pub use implementations::inline_parsing::link_target;
pub use implementations::inline_parsing::parse_file_link;
pub use implementations::inline_parsing::parse_inline;
pub use implementations::inline_parsing::parse_inline_document;
pub use implementations::search::block_texts;
pub use implementations::search::occurrences;
use structs::block_parser::BlockParser;
use structs::html_inline::HtmlInline;
use structs::inline_index::InlineIndex;
pub use structs::needle::Needle;
pub use structs::span::Span;
pub use structs::span_style::SpanStyle;
pub use structs::tag::Tag;
