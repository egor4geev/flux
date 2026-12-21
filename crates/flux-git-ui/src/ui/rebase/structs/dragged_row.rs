use gpui::SharedString;

/// A row being dragged to a new place.
#[derive(Clone)]
pub(in crate::ui::rebase) struct DraggedRow {
    pub(in crate::ui::rebase) index: usize,
    pub(in crate::ui::rebase) label: SharedString,
}
