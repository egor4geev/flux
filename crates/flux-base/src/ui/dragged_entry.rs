//! Dragged file-tree entry payload and its floating preview under the pointer.

/// The structs, one per file.
mod structs {
    pub(super) mod dragged_entry;
}
/// Trait implementations.
mod implementations {
    mod dragged_entry;
}

pub use structs::dragged_entry::DraggedEntry;
