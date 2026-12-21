use crate::model::prompt_input::conceal::Concealed;
use crate::model::prompt_input::field::DrawnLine;

/// The text drawn last, styled: made again only when the text changed.
pub struct Stretches {
    pub(crate) text: String,
    /// Its logical lines as drawn.
    pub(in crate::model::prompt_input::field) lines: Vec<DrawnLine>,
    /// Its marks hidden.
    pub(crate) concealed: Concealed,
}
