use gpui::EntityId;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(in crate::agents) enum RowId {
    Live(EntityId),
    Saved(String),
}
