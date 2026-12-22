//! The crate's contracts: the frames of the CLI that [`crate::process::Process`] hands its owner.

/// The enums, one per file.
mod enums {
    pub(super) mod incoming;
    pub(super) mod system;
}
/// The structs, one per file.
mod structs {
    pub(super) mod message;
}

pub use enums::incoming::Incoming;
pub use enums::system::System;
pub use structs::message::Message;
