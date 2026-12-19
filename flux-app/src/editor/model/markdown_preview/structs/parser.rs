use crate::editor::model::markdown_preview::{DocBlock, Open};

pub(in crate::editor::model::markdown_preview) struct Parser<'a> {
    pub(in crate::editor::model::markdown_preview) lines: &'a [&'a str],
    pub(in crate::editor::model::markdown_preview) offset: usize,
    pub(in crate::editor::model::markdown_preview) blocks: Vec<DocBlock>,
    pub(in crate::editor::model::markdown_preview) open: Open<'a>,
    /// The HTML blocks the parser is inside (`<div align="center">`): their tags, centered or not.
    pub(in crate::editor::model::markdown_preview) regions: Vec<(String, bool)>,
    /// The indents of the list items above the current one: their nesting.
    pub(in crate::editor::model::markdown_preview) list_indents: Vec<usize>,
}
