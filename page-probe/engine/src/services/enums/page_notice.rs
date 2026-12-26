/// Events delivered back to the owner on the UI thread.
#[derive(Clone, Debug)]
pub enum PageNotice {
    Ready,
    Error(String),
    Snapshot(std::sync::Arc<[u8]>),
    SnapshotFailed,
    Terminated,
}
