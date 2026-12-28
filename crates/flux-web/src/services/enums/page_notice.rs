/// Events delivered back to the owner on the UI thread.
#[derive(Clone, Debug)]
pub enum PageNotice {
    Ready,
    Resource { id: u32, path: String },
    Fetch { id: u32, url: String },
    Error(String),
    Snapshot(std::sync::Arc<[u8]>),
    SnapshotFailed,
    Terminated,
}
