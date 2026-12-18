use std::path::PathBuf;
use std::sync::Mutex;

use crate::services::private::Known;

/// A hidden session's private state directory; deleted on [`PrivateSession::remove`] or drop.
#[derive(Debug)]
pub struct PrivateSession {
    pub(in crate::services::private) dir: PathBuf,
    /// `CODEX_HOME` and the thread id once known, for removing the thread's artifacts.
    pub(in crate::services::private) known: Mutex<Known>,
}
