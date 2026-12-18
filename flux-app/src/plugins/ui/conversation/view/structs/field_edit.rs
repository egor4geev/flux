/// A change of the field: the characters `range` become `text`, then the characters `selected`
/// of the new text are selected.
#[derive(Debug, PartialEq)]
pub(in crate::plugins::ui::conversation::view) struct FieldEdit {
    pub(in crate::plugins::ui::conversation::view) range: std::ops::Range<usize>,
    pub(in crate::plugins::ui::conversation::view) text: String,
    pub(in crate::plugins::ui::conversation::view) selected: std::ops::Range<usize>,
}
