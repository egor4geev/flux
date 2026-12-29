use std::path::PathBuf;

/// Blocking local storage. All operations, including snapshot loads, belong on workers.
#[derive(Clone, Debug)]
pub struct BoardStore {
    pub(in crate::services::storage) root: PathBuf,
}
