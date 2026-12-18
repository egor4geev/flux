//! The contents of a single directory for the file tree.

/// The kind of a directory entry.
mod enums {
    pub(super) mod entry_kind;
}
/// Directory reads and natural name ordering.
mod implementations {
    pub(super) mod directory_read;
    pub(super) mod name_order;
}

pub use crate::api::DirEntry;
pub use enums::entry_kind::EntryKind;
pub use implementations::directory_read::list_dir;
pub use implementations::name_order::compare_names;
