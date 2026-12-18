use gpui::SharedString;

/// A row being dragged to a new place.
#[derive(Clone)]
pub(in crate::git::ui::rebase) struct DraggedRow {
    pub(in crate::git::ui::rebase) index: usize,
    pub(in crate::git::ui::rebase) label: SharedString,
}
