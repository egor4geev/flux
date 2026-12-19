//! Emoji lookup, skin tones and recent choices.

/// The structs, one per file.
mod structs {
    pub(super) mod category;
    pub(super) mod emoji;
    pub(super) mod recent;
}
/// Methods, trait implementations and free functions.
mod implementations {
    mod category;
    mod emoji;
    pub(super) mod lookup;
    pub(super) mod recent;
    pub(super) mod storage;
}

pub use implementations::lookup::{TONES, categories, find, search, tone_swatch, with_tone};
pub use implementations::recent::MAX_RECENT;
use implementations::storage::{parse, store_path_for, write};
pub use structs::category::Category;
pub use structs::emoji::{Emoji, Tone};
pub use structs::recent::Recent;
