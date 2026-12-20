use std::ops::Range;

use flux_core::Rope;

use crate::base::model::prompt_input::conceal::Span;

/// The text as it is shown: the spans' marks hidden. Positions are the document's characters; a
/// place is a position in the shown text. The positions around hidden marks are one place, and
/// the caret rests at one of them.
#[derive(Debug, Default)]
pub(in crate::base) struct Concealed {
    /// The hidden characters in runs: in order, apart.
    pub(in crate::base::model::prompt_input::conceal) runs: Vec<Range<usize>>,
    /// The place of each run (the shown characters before it).
    pub(in crate::base::model::prompt_input::conceal) at: Vec<usize>,
    pub(in crate::base::model::prompt_input::conceal) spans: Vec<Span>,
    /// The shown text: the field's motions work on it.
    pub(in crate::base) shown: Rope,
}
