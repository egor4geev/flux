use std::sync::Arc;

use gpui::RenderImage;

/// Decoded GPU image for a specific `(board_id, revision)` snapshot.
pub(in crate::ui::panel) struct CachedSnapshot {
    pub(in crate::ui::panel) board_id: String,
    pub(in crate::ui::panel) revision: u64,
    pub(in crate::ui::panel) image: Arc<RenderImage>,
}
