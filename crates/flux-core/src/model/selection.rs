//! Cursors and selections.

/// The structs, one per file.
mod structs {
    pub(super) mod range;
    pub(super) mod range_set;
}
/// The methods of the types above, one file per type.
mod implementations {
    mod range;
    mod range_set;
}

pub use structs::range::Range;
pub use structs::range_set::Selection;
