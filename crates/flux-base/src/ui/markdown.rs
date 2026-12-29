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
//! plugin, with its tooltip ([`crate::links`]).
//!
//! The Markdown preview (part 10.4, `markdown_preview`) parses whole documents with its own
//! block parser on the helpers here, and their inline text with [`parse_inline_document`]: the
//! inline HTML of READMEs (`<kbd>`, `<b>`, `<a href>`…) and `~~strikethrough~~` on top of the rest.
//!
//! [`highlight`]: crate::model::markdown::highlight
//! [`parse_inline_document`]: crate::model::markdown::parse_inline_document

/// The structs, one per file.
mod structs {
    pub(super) mod column_fit;
    pub(super) mod marks;
    pub(super) mod text_ids;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod callouts;
    pub(super) mod code_blocks;
    pub(super) mod column_fit;
    pub(super) mod marks;
    pub(super) mod rendering;
    pub(super) mod tables;
    pub(super) mod text_ids;
}

use implementations::callouts::render_callout;
pub use implementations::code_blocks::page_code_block;
use implementations::code_blocks::{chat_code_block, code_block};
pub use implementations::rendering::render;
pub use implementations::rendering::render_selectable;
pub use implementations::rendering::render_selectable_on;
pub use implementations::rendering::render_with_selection;
pub use implementations::rendering::styled_parts;
use implementations::rendering::{clickable, render_blocks_on, styled_parts_on};
use implementations::tables::render_table;
pub use structs::marks::Marks;

use structs::column_fit::ColumnFit;
use structs::text_ids::TextIds;
