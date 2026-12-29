use std::sync::Arc;

use gpui::RenderImage;

/// Decoded GPU image for a specific `(board_id, revision)` snapshot.
pub(in crate::ui::panel) struct CachedSnapshot {
    pub(in crate::ui::panel) board_id: String,
    pub(in crate::ui::panel) revision: u64,
    // A resize or theme change can regenerate the PNG without changing the document.
    pub(in crate::ui::panel) source: Arc<[u8]>,
    pub(in crate::ui::panel) image: Arc<RenderImage>,
}
