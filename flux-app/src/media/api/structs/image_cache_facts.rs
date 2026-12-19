//! Picture counts and bytes for one cache.

use crate::media::api::ImageCache;

/// What one cache holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ImageCacheFacts {
    pub cache: ImageCache,
    /// Pictures held decoded (an animation's frames count as one picture).
    pub images: usize,
    /// What their pixels take.
    pub bytes: u64,
}
