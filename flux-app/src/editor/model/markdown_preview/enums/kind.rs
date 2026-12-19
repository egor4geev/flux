use crate::base::markdown::{CodeBlock, Span, Table};
use crate::editor::model::markdown_preview::{AlertKind, DocBlock, Image, Marker};

#[derive(Debug, Clone, PartialEq)]
pub enum Kind {
    /// `anchor` — the slug a `#link` names it by, as GitHub makes them.
    Heading {
        level: u8,
        spans: Vec<Span>,
        anchor: String,
    },
    Paragraph(Vec<Span>),
    /// A list item: its nesting (0 — the top level), its marker, its text.
    Item {
        depth: usize,
        marker: Marker,
        spans: Vec<Span>,
    },
    /// A quote with the blocks inside it.
    Quote(Vec<DocBlock>),
    /// A GitHub alert: `> [!NOTE]` and the blocks after it.
    Alert {
        kind: AlertKind,
        blocks: Vec<DocBlock>,
    },
    Code(CodeBlock),
    Table(Table),
    Rule,
    /// Pictures standing alone: a row of them.
    Images(Vec<Image>),
}
