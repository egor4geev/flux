//! A video's storyboard: evenly spaced frames from the system's decoder, laid out in a grid with
//! timestamp badges, one JPEG.
//!
//! The types apart from the code: `structs/` holds the types, one per file; `implementations/`
//! their methods (named as the type's file) and the composing of the storyboard.

/// The structs, one per file.
mod structs {
    pub(super) mod raw_frame;
    pub(super) mod storyboard_options;
}
/// The code: the methods of the types above (named as the type's file) and the composing.
mod implementations {
    pub(super) mod composing;
    mod storyboard_options;
}

pub use implementations::composing::{sample_timestamps_ms, storyboard_grid, video_storyboard};
pub(crate) use structs::raw_frame::RawFrame;
pub use structs::storyboard_options::StoryboardOptions;
