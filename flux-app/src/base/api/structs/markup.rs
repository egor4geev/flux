//! The parent's markup of the prompt field's text (`base::prompt_input`).

use crate::base::prompt_input::{Look, Span};

/// The parent's markup of the text: the looks of its stretches — character ranges in order, not
/// overlapping; the rest is plain — and its spans, whose marks the field hides.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Markup {
    pub looks: Vec<(std::ops::Range<usize>, Look)>,
    pub spans: Vec<Span>,
}
