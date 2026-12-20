use crate::base::model::prompt_input::field::Look;

/// A logical line as drawn: its shown characters and their looks.
#[derive(Debug, PartialEq)]
pub(in crate::base::model::prompt_input::field) struct DrawnLine {
    /// The shown characters: no hidden marks, tabs as spaces, no line break.
    pub(in crate::base::model::prompt_input::field) display: String,
    /// The drawn column of each position of the line (`0..=` its length); empty when nothing in
    /// the line is hidden.
    pub(in crate::base::model::prompt_input::field) columns: Vec<usize>,
    /// The looks' stretches, in drawn columns.
    pub(in crate::base::model::prompt_input::field) looks: Vec<(std::ops::Range<usize>, Look)>,
}
