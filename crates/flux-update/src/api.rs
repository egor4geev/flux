//! The crate's vocabulary: the release a check finds and why Flux can't install it itself.

/// The enums, one per file.
mod enums {
    pub(super) mod cannot_install;
}
/// The structs, one per file.
mod structs {
    pub(super) mod release;
}

pub use enums::cannot_install::CannotInstall;
pub use structs::release::Release;
