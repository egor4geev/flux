use gpui::EntityId;

/// Stable identity of a row within a console section.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) enum RowId {
    Live(EntityId),
    Saved(String),
    Folder(String),
    FolderHistory(String),
}
