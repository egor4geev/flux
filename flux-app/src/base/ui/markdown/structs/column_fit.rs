/// How a table's column takes the table's width, as a browser lays out a table: it starts at its
/// longest word (narrower, its words would break) and grows by its longest cell — a column of short
/// codes stays narrow, one of sentences takes the room and wraps them (the author's call,
/// 2026-12-03: equal columns broke words in a narrow chat).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct ColumnFit {
    /// The longest word, in characters (at most [`TABLE_WORD_CAP`](crate::base::ui::markdown::implementations::tables::TABLE_WORD_CAP)).
    pub(in crate::base::ui::markdown) word: usize,
    /// The longest cell, in characters.
    pub(in crate::base::ui::markdown) cell: usize,
}
