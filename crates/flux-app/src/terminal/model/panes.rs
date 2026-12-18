//! The pane tree of a terminal tab: splits along an axis, each child with its share of the space.

/// The enums, one per file.
mod enums {
    pub(super) mod pane;
}
/// The structs, one per file.
mod structs {
    pub(super) mod split;
}
/// The methods of the tree: one file per type, named as the type's file.
mod implementations {
    mod pane;
}

pub(crate) use enums::pane::Pane;
pub(crate) use structs::split::Split;
