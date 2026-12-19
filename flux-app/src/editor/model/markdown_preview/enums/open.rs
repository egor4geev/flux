use crate::editor::model::markdown_preview::Marker;

pub(in crate::editor::model::markdown_preview) enum Open<'a> {
    None,
    Paragraph {
        start: usize,
        lines: Vec<&'a str>,
    },
    Item {
        start: usize,
        depth: usize,
        marker: Marker,
        lines: Vec<&'a str>,
    },
    Quote {
        start: usize,
        lines: Vec<&'a str>,
    },
}
