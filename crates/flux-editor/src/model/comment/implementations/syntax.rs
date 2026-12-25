use flux_syntax::Syntax;

use crate::model::comment::CommentSyntax;

/// Resolves the language at `byte` (preferring an embedded injection layer over the host language).
pub fn active_language_name<'a>(
    language: Option<&'a str>,
    syntax: Option<&'a Syntax>,
    byte: usize,
) -> Option<&'a str> {
    if let Some(syntax) = syntax {
        let (layer_lang, _) = syntax.tree_at(byte);
        return Some(layer_lang.name());
    }
    language
}

/// Comment delimiters for a language id (`c`, `cpp`, `rust`, `python`, `html`, …).
pub fn comment_syntax(language: Option<&str>) -> CommentSyntax {
    match language.unwrap_or("") {
        "c" | "cpp" | "rust" | "go" | "javascript" | "jsx" | "typescript" | "tsx" | "java"
        | "kotlin" | "swift" | "zig" | "dart" | "php" | "scss" | "less" | "jsonc" => {
            CommentSyntax {
                line: Some("//"),
                block: Some(("/*", "*/")),
            }
        }
        "css" => CommentSyntax {
            line: None,
            block: Some(("/*", "*/")),
        },
        "python" | "bash" | "shell" | "yaml" | "toml" | "makefile" | "dockerfile" | "dotenv"
        | "ruby" | "r" | "elixir" | "perl" | "ini" | "ignore" => CommentSyntax {
            line: Some("#"),
            block: None,
        },
        "sql" => CommentSyntax {
            line: Some("--"),
            block: Some(("/*", "*/")),
        },
        "lua" => CommentSyntax {
            line: Some("--"),
            block: Some(("--[[", "]]")),
        },
        "html" | "xml" | "vue" | "svelte" | "astro" | "angular" | "markdown" => CommentSyntax {
            line: None,
            block: Some(("<!--", "-->")),
        },
        _ => CommentSyntax {
            line: None,
            block: None,
        },
    }
}
