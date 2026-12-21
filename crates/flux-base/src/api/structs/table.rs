//! A Markdown table: its header, its columns' alignment and its rows (`base::markdown`).

use crate::api::Align;
use crate::markdown::Span;

#[derive(Debug, Clone, PartialEq)]
pub struct Table {
    pub header: Vec<Vec<Span>>,
    pub align: Vec<Align>,
    pub rows: Vec<Vec<Vec<Span>>>,
}
