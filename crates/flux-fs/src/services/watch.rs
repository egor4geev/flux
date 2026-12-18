//! Watching project files: on macOS this uses FSEvents (via `notify`), recursively over the whole
//! root with a single event stream and no separate watcher per directory.

/// The structs, one per file.
mod structs {
    pub(super) mod root_paths;
    pub(super) mod watcher;
}
/// Watcher setup and event path mapping.
mod implementations {
    mod root_paths;
    mod watcher;
}

pub use crate::api::FsChange;
use structs::root_paths::RootPaths;
pub use structs::watcher::Watcher;
