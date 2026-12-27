use crate::api::gallery::{SnapshotBytes, SnapshotRequest};

/// Lazy snapshot provider implemented by the host (storage 3.1 or scenario fixtures).
///
/// Invoked off the UI thread only for boards currently visible in the viewport or preview.
pub trait BoardSnapshotLoader: Send + Sync + 'static {
    fn load(&self, request: &SnapshotRequest) -> Option<SnapshotBytes>;
}
