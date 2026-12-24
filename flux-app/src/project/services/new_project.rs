//! Writing the files of a new project: nothing is overwritten, and what a failure left can be taken away.
//!
//! [`inspect`] says what stands at the place of the project; [`write()`] makes the folder and the files,
//! each only where nothing is yet, and never through a link. A failure halfway deletes nothing by
//! itself: it gives [`Unfinished`], whose [`undo`] takes away what this operation made, and only
//! while it is as it was made.

/// The enums, one per file.
mod enums {
    pub(super) mod destination;
    pub(super) mod write_error;
}
/// The structs, one per file.
mod structs {
    pub(super) mod unfinished;
}
/// The functions by purpose.
mod implementations {
    pub(super) mod inspection;
    pub(super) mod undoing;
    pub(super) mod writing;
}

pub(crate) use enums::destination::Destination;
pub(crate) use enums::write_error::WriteError;
pub(crate) use implementations::inspection::inspect;
pub(crate) use implementations::undoing::undo;
pub(crate) use implementations::writing::write;
pub(crate) use structs::unfinished::Unfinished;
