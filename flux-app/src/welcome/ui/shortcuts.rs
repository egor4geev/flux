//! The keys to remember (the tour's last slide, and Help → Keyboard Shortcuts): four groups — Find,
//! Code, Version Control, Windows — read from the real keymap, so they are the keys Flux answers
//! to; below them, the palette that shows every command with its keys.
//!
//! The commands are named as the palette and the launchpad name them, so a key learned here is
//! found under the same name there. A command without a key (a keymap that lost it) isn't listed.

/// The structs, one per file.
mod structs {
    pub(super) mod group;
}
/// The code: the groups of keys, the slide, the palette's picture.
mod implementations {
    pub(super) mod key_groups;
    pub(super) mod palette_picture;
    pub(super) mod slide;
}

use implementations::key_groups::groups;
use implementations::palette_picture::palette_picture;
pub use implementations::slide::render;
use structs::group::Group;
