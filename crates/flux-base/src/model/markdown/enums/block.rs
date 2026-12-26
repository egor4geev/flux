use crate::api::{CodeBlock, Table};
use crate::model::markdown::{CalloutKind, Span};

#[derive(Debug, Clone, PartialEq)]
pub enum Block {
    Paragraph(Vec<Span>),
    /// An ATX heading (`#`–`######`): its level (1–6) and its inline spans.
    Heading {
        level: u8,
        spans: Vec<Span>,
    },
    /// A list item: nesting depth (0 is the top level), the marker ("•", "1.", `- [x]`), optional
    /// task state (`Some(true)` for `- [x]`, `Some(false)` for `- [ ]`), and the text.
    Item {
        depth: usize,
        marker: String,
        checked: Option<bool>,
        spans: Vec<Span>,
    },
    Quote(Vec<Span>),
    /// A callout card (`> [!note] Title`): semantic kind, optional inline title spans (empty when
    /// omitted — drawn with the kind's localized default label), and nested blocks.
    Callout {
        kind: CalloutKind,
        title: Vec<Span>,
        blocks: Vec<Block>,
    },
    Code(CodeBlock),
    Rule,
    /// A GitHub-style table: `| a | b |`, a `|---|:---:|` row, then rows.
    Table(Table),
}
