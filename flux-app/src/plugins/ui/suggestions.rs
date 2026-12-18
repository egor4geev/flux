//! Plugin suggestions (stage 8.3), as JetBrains IDEs suggest plugins: a file Flux has no language
//! for, while the catalog has a plugin with one, gets a banner above the editor — Install, or Ignore
//! for this kind of file. Once the plugin is installed its language takes the file, and the banner
//! goes by itself. It slides down from under the tabs as it comes and fades away as it goes
//! ([`Slot`]).
//!
//! The banner looks at the catalog the process already has ([`crate::plugins::catalog`]: the disk
//! cache, then what was read); without any, the catalog is read once in the background.

/// The enums, one per file.
mod enums {
    pub(super) mod links;
}
/// The structs, one per file.
mod structs {
    pub(super) mod content;
    pub(super) mod frame;
    pub(super) mod slot;
    pub(super) mod suggestion;
}
/// Methods, trait implementations and free functions.
mod implementations {
    pub(super) mod banners;
    mod content;
    pub(super) mod rendering;
    mod slot;
}

use enums::links::Links;
pub use implementations::banners::*;
use implementations::rendering::{SLOTS, draw};
use structs::content::Content;
use structs::frame::Frame;
use structs::slot::Slot;
pub use structs::suggestion::Suggestion;
