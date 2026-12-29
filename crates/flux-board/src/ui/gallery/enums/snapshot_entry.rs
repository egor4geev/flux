use std::sync::Arc;

use gpui::RenderImage;

/// Decoded state of one board snapshot in [`SnapshotCache`](crate::ui::gallery::structs::snapshot_cache::SnapshotCache).
#[derive(Clone)]
pub(in crate::ui::gallery) enum SnapshotEntry {
    Ready(Arc<RenderImage>),
    Missing,
}
