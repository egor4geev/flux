use crate::base::model::prompt_input::conceal::Concealed;
use crate::base::model::prompt_input::field::DrawnLine;

/// The text drawn last, styled: made again only when the text changed.
pub(in crate::base) struct Stretches {
    pub(in crate::base) text: String,
    /// Its logical lines as drawn.
    pub(in crate::base::model::prompt_input::field) lines: Vec<DrawnLine>,
    /// Its marks hidden.
    pub(in crate::base) concealed: Concealed,
}
