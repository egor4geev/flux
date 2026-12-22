//! What plugins supply for a language and what the UI receives for highlighting and memory reports.

/// The enums, one per file.
mod enums {
    pub(super) mod precedence;
}
/// The structs, one per file.
mod structs {
    pub(super) mod grammar_store;
    pub(super) mod highlight;
    pub(super) mod highlight_span;
    pub(super) mod language_config;
}

pub use enums::precedence::Precedence;
pub use structs::grammar_store::GrammarStore;
pub use structs::highlight::Highlight;
pub use structs::highlight_span::HighlightSpan;
pub use structs::language_config::LanguageConfig;
