mod structs {
    pub(super) mod document;
    pub(super) mod entry;
}
mod implementations {
    pub(super) mod editing;
    pub(super) mod storage;
}
pub use implementations::storage::*;
