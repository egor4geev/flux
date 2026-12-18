use crate::base::ui::prompt_input::conceal::Concealed;
use crate::base::ui::prompt_input::field::DrawnLine;

/// The text drawn last, styled: made again only when the text changed.
pub(in crate::base::ui::prompt_input::field) struct Stretches {
    pub(in crate::base::ui::prompt_input::field) text: String,
    /// Its logical lines as drawn.
    pub(in crate::base::ui::prompt_input::field) lines: Vec<DrawnLine>,
    /// Its marks hidden.
    pub(in crate::base::ui::prompt_input::field) concealed: Concealed,
}
