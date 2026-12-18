/// One language's grammar stores and trees.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GrammarLine {
    /// The language's key: "rust".
    pub language: String,
    /// Its name for people: "Rust" (the key when the language isn't registered any more).
    pub name: String,
    /// The stores of its pool: waiting between parses or parsing now ([`flux_syntax::IDLE_STORES`]
    /// wait at most).
    pub stores: usize,
    /// Tabs of the language, and their trees' nodes.
    pub tabs: usize,
    pub nodes: usize,
}
