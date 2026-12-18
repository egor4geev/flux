use gpui::EntityId;

/// A divider being dragged: which group, which split (the path from the root), and which
/// boundary (between children `index` and `index + 1`).
#[derive(Clone)]
pub(in crate::terminal::ui::group) struct DraggedDivider {
    pub(in crate::terminal::ui::group) group: EntityId,
    pub(in crate::terminal::ui::group) path: Vec<usize>,
    pub(in crate::terminal::ui::group) index: usize,
}
