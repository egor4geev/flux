use std::sync::Mutex;

use crate::repo::Repo;
use crate::services::blob::Batch;

/// Reads files at revisions of one repository. Blocking; requests from several threads take turns.
pub struct BlobReader {
    pub(in crate::services::blob) repo: Repo,
    pub(in crate::services::blob) process: Mutex<Option<Batch>>,
}
