use std::sync::Arc;

use crate::services::picture_store::Spilled;

/// A picture's encoded bytes: in memory, or in the cache on disk.
#[derive(Clone, PartialEq, Eq)]
pub enum ImageBytes {
    Inline(Arc<[u8]>),
    Spilled(Arc<Spilled>),
}
