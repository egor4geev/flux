/// Sortable column of the gallery table (list) view.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ListColumn {
    Title,
    Category,
    Project,
    Agent,
    #[default]
    SavedAt,
    DataAt,
    OpenedAt,
}
