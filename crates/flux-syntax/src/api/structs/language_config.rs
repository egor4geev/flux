//! The grammar and queries a plugin registers for a language.

use crate::{GrammarSource, Precedence};

/// A language as a plugin describes it, resolved: the highlighting query is its text.
#[derive(Debug, Clone, PartialEq)]
pub struct LanguageConfig {
    /// The key: "rust", "typescript", "tsx". Also a name for code fences.
    pub name: String,
    /// Human-readable name: "Rust", "TypeScript".
    pub display_name: String,
    /// Extensions without the dot; matched in any case.
    pub extensions: Vec<String>,
    /// Exact file names: `Cargo.lock`, `.bashrc`.
    pub file_names: Vec<String>,
    /// Patterns of file names (plugin API 0.4): `.env.*`, `*.component.html` ([`crate::glob_matches`]).
    pub file_patterns: Vec<String>,
    /// More names for code fences and lookups by name: "rs", "py", "sh".
    pub aliases: Vec<String>,
    pub grammar: GrammarSource,
    /// The highlighting query (the plugin's query files, concatenated).
    pub highlights: String,
    /// The injections query (plugin API 0.4): which nodes hold text of another language — a
    /// `<script>`, a Markdown code block. Empty: the language embeds none.
    pub injections: String,
    pub precedence: Precedence,
}
