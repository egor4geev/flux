//! One entry in the memory report for WebAssembly grammars.

/// A live store.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GrammarStore {
    /// The WebAssembly language it has loaded (a pooled store loads only its own).
    pub language: String,
    /// It is parsing now; otherwise it waits in its language's pool.
    pub busy: bool,
}
