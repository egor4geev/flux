//! Syntax highlighting via tree-sitter with incremental parsing.
//!
//! The crate knows nothing about the UI or colors:
//! - [`Language`] is a grammar plus a highlighting query, created lazily; languages come from
//!   plugins and are registered at run time ([`register`], stage 8.3); [`language_for_path`] picks
//!   the language by file name (exact names, then patterns — [`glob_matches`] — then extensions);
//! - a language may embed others (injections, plugin API 0.4): an HTML `<script>`, a Markdown code
//!   block — [`Syntax`] parses them as layers over the document's tree (`injection`), and
//!   highlighting paints them over their host;
//! - [`Syntax`] is the document tree: cheap edits via [`ChangeSet`](flux_core::ChangeSet) and
//!   parsing as a [`ParseJob`], which the application runs wherever it likes (usually in the
//!   background, since parsing must not block the UI thread);
//! - [`HighlightMap`] maps capture names (`keyword`, `function.method`…) to theme scope indices,
//!   and [`Syntax::highlight_lines`] returns the spans for lines;
//! - grammars are compiled into Flux (JavaScript, TypeScript) or WebAssembly modules of plugins,
//!   run by tree-sitter on wasmtime (`wasm`): never on the UI thread, each parse on a thread of its
//!   own ([`ParseJob::spawn`]), under a watchdog; [`set_wasm_cache_dir`] keeps compiled grammars on
//!   disk; their parsers share a pool of stores per language, and [`grammar_stores`] lists the
//!   stores (the memory report).
//!
//! Positions are characters on the outside (as everywhere in flux) and UTF-8 bytes and tree-sitter
//! points on the inside.

/// The language settings, highlighted spans and store information exchanged with callers.
mod api;
/// Languages, edits, incremental parsing and highlighting.
mod model {
    mod edit;
    pub(crate) mod highlight;
    mod injection;
    pub(crate) mod language;
    /// The test languages: only in builds of the tests (`standard-languages`).
    #[cfg(feature = "standard-languages")]
    #[doc(hidden)]
    pub mod standard;
    pub(crate) mod syntax;
    mod text;
}
/// Tree-sitter allocations, WebAssembly grammars and their parser stores.
mod services {
    pub(crate) mod alloc;
    pub(crate) mod stores;
    pub(crate) mod wasm;
}

pub use api::{GrammarStore, Highlight, HighlightSpan, LanguageConfig, Precedence};
pub use flux_platform::glob::{check_glob, glob_matches};
pub use model::highlight::{HighlightMap, HighlightMaps};
pub use model::language::{
    GrammarSource, Language, WasmModule, builtin_grammar, builtin_grammar_names, generation,
    injected_language, language_by_name, language_for_path, languages, register, unregister,
};
#[cfg(feature = "standard-languages")]
#[doc(hidden)]
pub use model::standard;
pub use model::syntax::{Injection, ParseJob, ParseResult, Syntax};
pub use services::alloc::{count_tree_sitter_memory, tree_sitter_memory};
pub use services::stores::{IDLE_STORES, STORE_ESTIMATE, grammar_stores};
pub use services::wasm::{PARSE_LIMIT, set_wasm_cache_dir};
pub use tree_sitter;
