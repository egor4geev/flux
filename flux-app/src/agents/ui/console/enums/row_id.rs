use gpui::EntityId;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(in crate::agents::ui::console) enum RowId {
    Live(EntityId),
    Saved(String),
}
