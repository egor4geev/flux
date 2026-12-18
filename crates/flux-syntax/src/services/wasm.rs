//! WebAssembly grammars (stage 8.3): tree-sitter grammars compiled to WebAssembly (`tree-sitter build
//! --wasm`) that plugins ship, run by tree-sitter's `wasm` feature on wasmtime.
//!
//! - One engine for the process ([`engine`]): it compiles a grammar's functions on several threads
//!   and, once the application names a folder ([`set_wasm_cache_dir`]), keeps compiled grammars on
//!   disk — a cached grammar loads in ~1–6 ms instead of 4–50 ms and takes a quarter of the memory.
//!   With the cache, a grammar is compiled by a short-lived engine of its own ([`compile_aside`]):
//!   an engine that compiled keeps the compiler's working memory until it is dropped.
//! - A [`Language`] loads its module once ([`load`]): a loader store compiles it, and the loaded
//!   grammar stays usable after the store is gone.
//! - A parser of a WebAssembly grammar has a store of its own ([`new_store`]): it instantiates the
//!   grammar on first use (microseconds) and moves between threads with the parser. A grammar is
//!   never loaded into a store twice: a reloaded plugin makes a new [`Language`], and with it new
//!   parsers (a store keeps every module loaded into it until it is dropped).
//! - A grammar's external scanner is a plugin's code. A crash in it is caught: the parse fails, the
//!   parser keeps working. A scanner that never returns can't be stopped (tree-sitter gives wasmtime
//!   no deadline), so these grammars are never parsed on the UI thread, every parse of one runs on a
//!   thread of its own ([`crate::ParseJob::spawn`]), and a watchdog ([`Watch`]) marks a grammar
//!   whose parse runs longer than [`PARSE_LIMIT`] as failed: Flux stops parsing it, and the stuck
//!   thread is left behind.

/// The structs, one per file.
mod structs {
    pub(super) mod running;
    pub(super) mod watch;
    pub(super) mod watchdog;
}
/// Type implementations and related functions.
mod implementations {
    pub(super) mod engine;
    pub(super) mod watch;
    pub(super) mod watchdog_thread;
}

pub(crate) use implementations::engine::load;
pub(crate) use implementations::engine::new_store;
pub use implementations::engine::set_wasm_cache_dir;
pub use implementations::watch::PARSE_LIMIT;
use implementations::watch::WAKE;
use implementations::watch::WATCHDOG;
use implementations::watchdog_thread::watch;
use structs::running::Running;
pub(crate) use structs::watch::Watch;
use structs::watchdog::Watchdog;
