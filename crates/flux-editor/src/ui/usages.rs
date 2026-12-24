//! Find Usages (⌥F7), and Go to Definition with several of them: a card at the caret with the places
//! under the names of their files (`model::locations`).
//!
//! - The filter has the keyboard: ↑↓, Page Up / Down and Enter work from it; Enter or a click opens
//!   the place, Esc goes back to the text.
//! - A server that takes its time: the card is there with "Loading…" and gets its places later.

/// The structs, one per file.
mod structs {
    pub(super) mod usages_card;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod place_row;
    pub(super) mod usages_card;
}

pub use implementations::usages_card::CARD_HEIGHT;
pub use structs::usages_card::{ConfirmPlace, UsagesCard};

use implementations::place_row::{file_row, place_row};
