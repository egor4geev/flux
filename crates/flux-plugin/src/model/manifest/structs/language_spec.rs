use crate::api::QueryPrecedence;

/// A language (stage 8.3): which files are of it, its grammar and its highlighting query.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LanguageSpec {
    /// The key Flux knows the language by: "rust", "typescript", "tsx". Lowercase letters,
    /// digits, `-`, `_`, `+`, `#`. Also a name of code fences.
    pub id: String,
    /// The name people read: "Rust".
    pub name: String,
    /// Extensions without the dot, in lowercase ("rs"); a file matches in any case.
    pub extensions: Vec<String>,
    /// Exact file names ("Cargo.lock", ".bashrc").
    pub file_names: Vec<String>,
    /// Patterns of file names (API 0.4): `*` any run of characters, `?` one, `[…]` one of a set;
    /// ".env.*", "*.component.html". Exact names win over them, they win over extensions.
    pub file_patterns: Vec<String>,
    /// More names of code fences: "rs", "py".
    pub aliases: Vec<String>,
    /// The id of one of the plugin's `[[grammars]]`.
    pub grammar: String,
    /// Highlighting query files in the plugin's folder, concatenated in this order.
    pub highlights: Vec<String>,
    /// Injections query files (API 0.4), concatenated in this order: which nodes hold text of
    /// another language.
    pub injections: Vec<String>,
    pub precedence: QueryPrecedence,
    /// The language id language servers know it by (`textDocument/didOpen`): "typescriptreact";
    /// the id by default.
    pub lsp_id: Option<String>,
    /// The icon of the language's files: a monochrome 16×16 SVG in the plugin's folder, drawn when
    /// the icon theme has none for these files.
    pub icon: Option<String>,
    /// The icon's color: a shade of the theme's palette ("orange", "blue", "text-muted"…) or
    /// "#rrggbb".
    pub icon_color: Option<String>,
}
