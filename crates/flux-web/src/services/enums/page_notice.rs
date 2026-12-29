/// Events delivered back to the owner on the UI thread.
#[derive(Clone, Debug)]
pub enum PageNotice {
    Ready,
    Inspection { id: u32, payload: String },
    Diagnostic(String),
    Resource { id: u32, path: String },
    Fetch { id: u32, url: String },
    FetchBlocked(String),
    Error(String),
    Snapshot(std::sync::Arc<[u8]>),
    SnapshotFailed,
    Terminated,
}
