//! The files a server watches (part 10.5): it registers globs for `workspace/didChangeWatchedFiles`
//! (`client/registerCapability`), the window reports what changed on disk, and only the changes
//! that match go to the server. rust-analyzer registers relative patterns from the project root
//! (`**/*.rs`, `**/Cargo.{lock,toml}`) and absolute paths; gopls — `**/*.{go,mod,sum,work}`.

/// The structs, one per file.
mod structs {
    pub(super) mod watcher;
    pub(super) mod watchers;
}
/// Methods by type and free functions by purpose.
mod implementations {
    mod watcher;
    pub(super) mod watchers;
}

pub(crate) use implementations::watchers::METHOD;
use structs::watcher::Watcher;
pub(crate) use structs::watchers::Watchers;
