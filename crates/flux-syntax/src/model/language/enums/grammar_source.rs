use crate::model::language::WasmModule;
#[cfg(doc)]
use crate::model::language::builtin_grammar;

/// Where a language's grammar comes from.
#[derive(Clone, PartialEq)]
pub enum GrammarSource {
    /// A grammar compiled into Flux, by name ([`builtin_grammar`]).
    Builtin(String),
    /// A tree-sitter grammar compiled to WebAssembly, shipped by a plugin. `name` is the grammar's
    /// own name: the module exports `tree_sitter_<name>`.
    Wasm { name: String, module: WasmModule },
}
