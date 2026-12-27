use gpui::Task;

use crate::api::gallery::SavedBoardSummary;

/// Temporary undo toast shown after deleting a board from the gallery.
pub(in crate::ui::gallery) struct GalleryUndoBanner {
    pub board: SavedBoardSummary,
    pub original_index: usize,
    pub _dismiss_task: Task<()>,
}
