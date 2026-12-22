//! Where a grammar comes from: a WebAssembly file of the plugin or a grammar built into Flux.

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GrammarSourceSpec {
    /// A `.wasm` in the plugin's folder (`tree-sitter build --wasm`). `symbol` is the grammar's
    /// own name: the module exports `tree_sitter_<symbol>`.
    Wasm { path: String, symbol: String },
    /// A grammar compiled into Flux, by name: only Flux's bundled plugins have them.
    Builtin(String),
}
