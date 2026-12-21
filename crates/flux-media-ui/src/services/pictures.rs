//! Pictures of plugins (API 0.5, FluxGram part 1): the `image` element, avatars, and the photos,
//! stickers and link previews of a conversation. A plugin names a picture by its absolute path;
//! Flux decodes it off the window's thread (the background executor) at the size it is shown and
//! keeps the decoded pictures within a memory budget, the least recently drawn going first — not
//! gpui's `img(path)`, whose asset cache never lets a picture go. An evicted picture leaves the
//! windows' sprite atlases too (`App::drop_image`).
//!
//! A picture that isn't there yet shows its placeholder: the tiny JPEG a message carries
//! (`image-spec.preview`), decoded and blurred here as well, or a dim box of the picture's size.
//! Animated GIF and WebP show their first frame.
//!
//! A picture is cut to the proportions of its box (its middle) before it is scaled: gpui rounds an
//! image's own corners, so a picture that overflowed its box (covering it) would lose the rounded
//! and the round corners to the box's straight edges.

/// The enums, one per file.
mod enums {
    pub(super) mod key;
    pub(super) mod slot;
}
/// The structs, one per file.
mod structs {
    pub(super) mod pictures;
}
/// Methods, trait implementations and free functions.
mod implementations {
    pub(super) mod cache;
    pub(super) mod decoding;
    mod pictures;
}

use enums::key::Key;
use enums::slot::Slot;
pub use implementations::cache::*;
use implementations::decoding::{decode_file, decode_preview};
pub use structs::pictures::Pictures;
