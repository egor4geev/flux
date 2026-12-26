//! Per-chat boards. No native page is created until the host asks for the active document.
mod model {
    pub mod enums {
        pub mod placement;
    }
    pub mod structs {
        pub mod board;
        pub mod deck;
    }
    mod implementations {
        mod board;
        mod deck;
    }
}
pub use flux_web::{Command, Document, Event};
pub use model::enums::placement::Placement;
pub use model::structs::{board::Board, deck::Deck};
