use std::collections::HashSet;
use std::sync::Arc;
use std::time::Instant;

use gpui::{EntityId, RenderImage};

pub(in crate::plugins::services::images) enum Slot {
    /// Being decoded; the views that asked are drawn again when it is ready.
    Loading(HashSet<EntityId>),
    Ready {
        image: Arc<RenderImage>,
        bytes: usize,
        used: Instant,
        /// The views that drew it: drawn again when it goes — a cached view (the left island's
        /// window) would go on painting the atlas tile it no longer has.
        views: HashSet<EntityId>,
    },
    /// The file isn't there or isn't a picture: the placeholder stays.
    Failed,
}
