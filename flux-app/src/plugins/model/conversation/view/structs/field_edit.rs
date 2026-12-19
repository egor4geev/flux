/// A change of the field: the characters `range` become `text`, then the characters `selected`
/// of the new text are selected.
#[derive(Debug, PartialEq)]
pub(in crate::plugins) struct FieldEdit {
    pub(in crate::plugins) range: std::ops::Range<usize>,
    pub(in crate::plugins) text: String,
    pub(in crate::plugins) selected: std::ops::Range<usize>,
}
