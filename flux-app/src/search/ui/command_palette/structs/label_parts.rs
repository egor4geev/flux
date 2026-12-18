/// A label split into the namespace (chip) and the name; match positions are in characters of each
/// part.
#[derive(Debug, PartialEq, Eq)]
pub(in crate::search::ui::command_palette) struct LabelParts {
    pub(in crate::search::ui::command_palette) namespace: String,
    pub(in crate::search::ui::command_palette) namespace_positions: Vec<usize>,
    pub(in crate::search::ui::command_palette) title: String,
    pub(in crate::search::ui::command_palette) title_positions: Vec<usize>,
}
