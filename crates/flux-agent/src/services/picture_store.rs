//! The encoded bytes of the pictures in agents' transcripts (release 0.9.0, step «heap»): a
//! screenshot pasted into a message, a picture a tool read. A restored chat used to keep every
//! picture's PNG/JPEG in memory (≈ 0.32 MB per MB of a transcript); now each one is written once
//! to a content-addressed cache on disk (`<caches>/transcript-pictures/<hash>.<ext>`) and the
//! chat keeps a small handle ([`ImageBytes::Spilled`]) that reads the bytes back when a thumbnail
//! is decoded, the picture is opened, copied, saved or sent again.
//!
//! The cache is set up by the app at start ([`set_spill_dir`]): until then (tests, the MCP
//! bridge) pictures stay in memory. It is trimmed there, oldest first, to [`SPILL_BUDGET`]; a
//! picture found again is touched, so the pictures of chats in use stay. A picture whose file
//! went missing (cleaned by hand) reads as empty: its thumbnail isn't shown.

/// The enums, one per file.
mod enums {
    pub(super) mod image_bytes;
}
/// The structs, one per file.
mod structs {
    pub(super) mod spilled;
}
/// The code: the methods and conversions of the type above (named as its file) and the cache on
/// disk.
mod implementations {
    mod image_bytes;
    pub(super) mod picture_cache;
}

pub use enums::image_bytes::ImageBytes;
pub use implementations::picture_cache::{
    SPILL_BUDGET, from_base64, from_bytes, from_file, inline_bytes, set_spill_dir,
};
pub use structs::spilled::Spilled;
