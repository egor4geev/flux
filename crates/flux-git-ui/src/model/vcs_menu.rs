//! What applies in the menu of version control operations (⌃V) right now, without a window.

/// The structs, one per file.
mod structs {
    pub(super) mod available;
    pub(super) mod facts;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod available;
}

pub(crate) use structs::available::Available;
pub(crate) use structs::facts::Facts;
