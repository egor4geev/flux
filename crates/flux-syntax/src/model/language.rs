//! Language registry (stage 8.3): languages come from plugins. A plugin's `[[languages]]` entry,
//! resolved by the application into a [`LanguageConfig`] (the queries read from the plugin's files,
//! where the grammar's module is: [`WasmModule`]), is registered under the plugin's id ([`register`]); detection by file path
//! ([`language_for_path`]), by name ([`language_by_name`]) and by the name an injection gives
//! ([`injected_language`]) look through what is registered.
//!
//! A grammar is either compiled into Flux ([`GrammarSource::Builtin`], [`builtin_grammar`]) or a
//! tree-sitter grammar compiled to WebAssembly that a plugin ships ([`GrammarSource::Wasm`]).
//!
//! The grammar and query are created lazily and only once (`OnceLock`): compiling a query costs
//! from a fraction of a millisecond up to ~20 ms (Rust in release), loading a WebAssembly grammar
//! compiles its module (1–50 ms, [`crate::services::wasm`]), and most languages won't need either during a
//! session. A [`Language`] is shared as an `Arc` and is `Sync`, so it can be handed to a background
//! thread; [`ParseJob::run`](crate::ParseJob::run) loads the grammar and compiles the query there,
//! so the UI thread doesn't pay for it.

/// The enums, one per file.
mod enums {
    pub(super) mod grammar_source;
    pub(super) mod wasm_module;
}
/// The structs, one per file.
mod structs {
    pub(super) mod registered_language;
    pub(super) mod registry;
}
/// Type implementations and related functions.
mod implementations {
    pub(super) mod builtin_grammars;
    pub(super) mod grammar_loading;
    mod grammar_source;
    mod registered_language;
    pub(super) mod registration;
    mod wasm_module;
}

pub use enums::grammar_source::GrammarSource;
pub use enums::wasm_module::WasmModule;
pub use implementations::builtin_grammars::builtin_grammar;
pub use implementations::builtin_grammars::builtin_grammar_names;
use implementations::grammar_loading::disable_property_patterns;
use implementations::grammar_loading::load_grammar;
pub use implementations::registration::generation;
pub use implementations::registration::injected_language;
pub use implementations::registration::language_by_name;
pub use implementations::registration::language_for_path;
pub use implementations::registration::languages;
pub use implementations::registration::register;
pub use implementations::registration::unregister;
pub use structs::registered_language::Language;
use structs::registry::Registry;
