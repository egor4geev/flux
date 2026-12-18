//! The WebAssembly stores of the parsers: pooled by language, counted for the memory report
//! (release 0.9.0).
//!
//! A parser of a WebAssembly grammar needs a store, and a store costs ≈ 1.15 MB: it holds an
//! instance of the grammar with its tables. A store used to live with each tab (and one more with
//! each tab's embedded layers): 30 tabs of a plugin's Rust grammar kept 30 stores. Now each
//! WebAssembly language has a pool ([`StorePool`]): a parse — of a document or of an embedded
//! layer — takes a parser with its store from its language's pool and gives it back when it ends;
//! the pool keeps [`IDLE_STORES`] of them between parses and lets the rest go. Parses that run at
//! the same time (a start that parses many tabs) get stores of their own, which go when they end.
//!
//! A [`GrammarParser`] carries its store's [`StoreCount`] beside it — into a [`crate::ParseJob`]
//! on another thread and back — so a store is counted exactly while it lives. What a store takes
//! can't be read: [`STORE_ESTIMATE`] is a measured average.

/// The structs, one per file.
mod structs {
    pub(super) mod grammar_parser;
    pub(super) mod store_count;
    pub(super) mod store_pool;
}
/// Type implementations and related functions.
mod implementations {
    mod grammar_parser;
    mod store_count;
    pub(super) mod store_pool;
    pub(super) mod store_registry;
}

pub use implementations::store_pool::IDLE_STORES;
pub use implementations::store_registry::STORE_ESTIMATE;
pub use implementations::store_registry::grammar_stores;
use implementations::store_registry::registry;
pub(crate) use structs::grammar_parser::GrammarParser;
pub(crate) use structs::store_count::StoreCount;
pub(crate) use structs::store_pool::StorePool;
