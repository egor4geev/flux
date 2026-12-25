//! The files looked at lately, by project: the file finder offers them first. They live while Flux
//! runs; after a restart the open tabs stand in for them.

/// The structs, one per file.
mod structs {
    pub(super) mod recent_files;
}
/// Methods and trait implementations by type, free functions by purpose.
mod implementations {
    mod recent_files;
    pub(super) mod recording;
}

pub(crate) use implementations::recording::{recent, record};
use structs::recent_files::RecentFiles;
