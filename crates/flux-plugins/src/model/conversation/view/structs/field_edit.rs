/// A change of the field: the characters `range` become `text`, then the characters `selected`
/// of the new text are selected.
#[derive(Debug, PartialEq)]
pub(crate) struct FieldEdit {
    pub(crate) range: std::ops::Range<usize>,
    pub(crate) text: String,
    pub(crate) selected: std::ops::Range<usize>,
}
