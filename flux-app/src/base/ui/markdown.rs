//! Documentation from language servers (hover, completion item docs): a Markdown subset parsed into
//! blocks and drawn with the design system. Servers send small, regular Markdown — signatures in
//! fenced code blocks, paragraphs with `code`, emphasis and links, lists, rules — so this is not a
//! CommonMark implementation: whatever it doesn't recognize stays plain text.
//!
//! Code blocks are highlighted with flux-syntax ([`highlight`]) off the UI thread: by the fence's
//! language, otherwise by the document's.
//!
//! The Claude chat (stage 9) draws Claude's answers with it too: GitHub-style tables, and code
//! blocks with a copy button, texts selectable with the mouse ([`render_selectable`]).
//!
//! Links click (part 10.3): a web link (`[text](https://…)`, `<https://…>`, a bare `https://…`)
//! opens in the browser, with its address on hover; a plugin's link (`TRACK-142`) goes to its
//! plugin, with its tooltip ([`crate::base::links`]).
//!
//! The Markdown preview (part 10.4, [`crate::editor::markdown_preview`]) parses whole documents with its own
//! block parser on the helpers here, and their inline text with [`parse_inline_document`]: the
//! inline HTML of READMEs (`<kbd>`, `<b>`, `<a href>`…) and `~~strikethrough~~` on top of the rest.

/// The enums, one per file.
mod enums {
    pub(super) mod block;
    pub(super) mod open;
}
/// The structs, one per file.
mod structs {
    pub(super) mod block_parser;
    pub(super) mod column_fit;
    pub(super) mod html_inline;
    pub(super) mod marks;
    pub(super) mod span;
    pub(super) mod span_style;
    pub(super) mod tag;
    pub(super) mod text_ids;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod block_parser;
    pub(super) mod block_parsing;
    pub(super) mod code_blocks;
    pub(super) mod code_highlighting;
    pub(super) mod column_fit;
    pub(super) mod html_inline;
    pub(super) mod html_tags;
    pub(super) mod inline_parsing;
    pub(super) mod marks;
    pub(super) mod rendering;
    pub(super) mod span;
    pub(super) mod tables;
    pub(super) mod tag;
    pub(super) mod text_ids;
}

pub use enums::block::Block;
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
pub(crate) use implementations::code_blocks::chat_code_block;
pub use implementations::code_highlighting::highlight;
pub(crate) use implementations::code_highlighting::highlight_code;
pub use implementations::code_highlighting::scopes;
pub(crate) use implementations::html_tags::entity;
pub(crate) use implementations::html_tags::tag_at;
pub(crate) use implementations::inline_parsing::link;
pub(crate) use implementations::inline_parsing::link_target;
pub use implementations::inline_parsing::parse_inline;
pub use implementations::inline_parsing::parse_inline_document;
pub use implementations::rendering::block_texts;
pub(crate) use implementations::rendering::is_web_link;
pub use implementations::rendering::occurrences;
pub use implementations::rendering::render;
pub use implementations::rendering::render_selectable;
pub use implementations::rendering::render_with_selection;
pub(crate) use implementations::rendering::styled_parts;
pub(crate) use implementations::tables::column_fits;
pub(crate) use implementations::tables::table_frame;
pub(crate) use structs::column_fit::ColumnFit;
pub use structs::marks::Marks;
pub use structs::span::Span;
pub use structs::span_style::SpanStyle;
pub(crate) use structs::tag::Tag;

use enums::open::Open;
use implementations::code_blocks::code_block;
#[cfg(test)]
use implementations::code_highlighting::fence_language;
use implementations::html_tags::{decode_entities, html_inline};
use implementations::inline_parsing::inline;
use implementations::rendering::clickable;
use implementations::tables::render_table;
use structs::block_parser::BlockParser;
use structs::html_inline::HtmlInline;
use structs::text_ids::TextIds;

pub(crate) use crate::base::api::{Align, CodeBlock, Table};
