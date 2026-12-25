use std::cell::Cell;

use gpui::Hsla;

use crate::model::markdown::Needle;

/// The matches of a search to mark in the texts of one entry as they are drawn (part 10.2): every
/// match gets `color`; the `active`-th one (counted over the entry's texts in drawing order, from
/// 0) gets `active_color`. `count` goes up as texts are marked.
pub struct Marks {
    pub needle: Needle,
    pub active: Option<usize>,
    pub count: Cell<usize>,
    pub color: Hsla,
    pub active_color: Hsla,
}
