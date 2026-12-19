//! The video player the app holds and the frames it hands out; the system's backend does the work.
//!
//! The types apart from the code: `enums/` and `structs/` hold the types, one per file;
//! `implementations/` their methods, one file per type, named as the type's file.

/// The enums, one per file.
mod enums {
    pub(super) mod frame;
}
/// The structs, one per file.
mod structs {
    pub(super) mod video_player;
}
/// The methods of the types above: one file per type, named as the type's file.
mod implementations {
    mod frame;
    mod video_player;
}

pub use enums::frame::Frame;
pub use structs::video_player::VideoPlayer;
