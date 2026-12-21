use gpui::EntityId;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) enum RowId {
    Live(EntityId),
    Saved(String),
}
