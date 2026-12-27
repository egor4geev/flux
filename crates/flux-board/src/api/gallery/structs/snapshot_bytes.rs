use std::sync::Arc;

/// Encoded image payload (PNG, JPEG, or WebP) returned lazily by the host for a board snapshot.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SnapshotBytes {
    pub bytes: Arc<[u8]>,
    pub media_type: String,
}
