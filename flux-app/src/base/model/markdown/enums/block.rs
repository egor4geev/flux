use crate::base::api::{CodeBlock, Table};
use crate::base::model::markdown::Span;

#[derive(Debug, Clone, PartialEq)]
pub enum Block {
    Paragraph(Vec<Span>),
    Heading(Vec<Span>),
    /// A list item: nesting depth (0 is the top level), the marker ("•", "1."), the text.
    Item {
        depth: usize,
        marker: String,
        spans: Vec<Span>,
    },
    Quote(Vec<Span>),
    Code(CodeBlock),
    Rule,
    /// A GitHub-style table: `| a | b |`, a `|---|:---:|` row, then rows.
    Table(Table),
}
