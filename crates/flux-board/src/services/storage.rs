//! Local gallery, independent of chat persistence. Only a committed manifest makes a
//! revision visible. Its payload files are immutable, and their paths are derived locally.

mod structs {
    pub(super) mod board_store;
    pub(super) mod manifest;
}
mod implementations {
    mod board_store;
    mod files;
    mod manifest;
    mod snapshot;
    #[cfg(test)]
    mod tests;
}

pub use structs::board_store::BoardStore;
use structs::manifest::Manifest;
