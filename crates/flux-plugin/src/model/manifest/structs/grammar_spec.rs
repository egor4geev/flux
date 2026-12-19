use crate::api::GrammarSourceSpec;

/// A tree-sitter grammar: compiled to WebAssembly and shipped with the plugin, or compiled into
/// Flux.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GrammarSpec {
    /// The id `[[languages]]` name it by.
    pub id: String,
    pub source: GrammarSourceSpec,
}
