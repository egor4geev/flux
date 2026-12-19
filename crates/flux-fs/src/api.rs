//! What a directory read returns and what the watcher reports.

mod enums {
    pub(super) mod fs_change;
}
mod structs {
    pub(super) mod dir_entry;
}

pub use enums::fs_change::FsChange;
pub use structs::dir_entry::DirEntry;
