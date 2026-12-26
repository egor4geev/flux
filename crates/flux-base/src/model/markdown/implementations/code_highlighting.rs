//! Highlighting code: a fence's language and its scopes.

use std::path::Path;
use std::sync::Arc;

use flux_core::Rope;
use flux_syntax::{HighlightMap, Language, Syntax, language_by_name, language_for_path};
use gpui::App;

use crate::api::CodeBlock;
use crate::model::markdown::Block;
use crate::theme::Theme;

/// Highlights the code blocks: by the fence's language, otherwise by `fallback` (the language of
/// the document the documentation is about). `scopes` are the theme scopes. Parses synchronously,
/// and may compile a language's query: call it off the UI thread.
pub fn highlight(blocks: &mut [Block], fallback: Option<Arc<Language>>, scopes: &[String]) {
    for block in blocks {
        match block {
            Block::Code(code) => highlight_code(code, fallback.clone(), scopes),
            Block::Callout { blocks, .. } => highlight(blocks, fallback.clone(), scopes),
            _ => {}
        }
    }
}

/// Whether any block (including blocks nested inside a callout) is a fenced code block.
pub fn has_code(blocks: &[Block]) -> bool {
    blocks.iter().any(|block| match block {
        Block::Code(_) => true,
        Block::Callout { blocks, .. } => has_code(blocks),
        _ => false,
    })
}

/// Skip tree-sitter highlighting for very large code blocks (logs, dumps) to avoid stalling
/// background workers or inflating memory.
const MAX_HIGHLIGHT_BYTES: usize = 256 * 1024;

/// Highlights one code block, as [`highlight`] does (off the UI thread).
pub fn highlight_code(code: &mut CodeBlock, fallback: Option<Arc<Language>>, scopes: &[String]) {
    if code.text.len() > MAX_HIGHLIGHT_BYTES {
        return;
    }
    let language = match &code.language {
        Some(info) => fence_language(info),
        None => fallback,
    };
    let Some(language) = language else {
        return;
    };
    let text = Rope::from_str(&code.text);
    let mut syntax = Syntax::new(language.clone());
    let Some(job) = syntax.parse_job(&text) else {
        return;
    };
    let result = if language.is_wasm() {
        // A plugin's grammar parses on a thread of its own: a scanner that never returns leaves
        // that thread stuck, not this one (flux-syntax's watchdog turns the grammar off).
        let (sender, receiver) = std::sync::mpsc::channel();
        job.spawn(move |result| {
            sender.send(result).ok();
        });
        match receiver.recv_timeout(flux_syntax::PARSE_LIMIT) {
            Ok(result) => result,
            Err(_) => return,
        }
    } else {
        job.run()
    };
    syntax.finish(result);
    let map = HighlightMap::new(&language, scopes);
    code.highlights = syntax.highlight_lines(&text, 0..text.len_lines(), &map);
}

/// The theme's scope names, for [`highlight`] off the UI thread.
pub fn scopes(cx: &App) -> Vec<String> {
    Theme::get(cx)
        .syntax_scopes()
        .into_iter()
        .map(String::from)
        .collect()
}

/// The language of a fence's info string: a language's name ("rust") or alias (a plugin's
/// `aliases`), an extension ("rs", "py"), or a common alias.
pub(in crate::model::markdown) fn fence_language(info: &str) -> Option<Arc<Language>> {
    let name = match info {
        "golang" => "go",
        "python3" | "py3" => "python",
        "shell" | "console" | "shellscript" => "bash",
        other => other,
    };
    language_by_name(name).or_else(|| language_for_path(Path::new(&format!("code.{name}"))))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::markdown::parse;

    #[test]
    fn code_blocks_get_highlighted() {
        flux_syntax::standard::register();
        let scopes: Vec<String> = Theme::flux_night()
            .syntax_scopes()
            .iter()
            .map(|s| s.to_string())
            .collect();
        let mut blocks = parse("```rust\nfn main() {}\nlet x = 1;\n```\n```\nplain\n```");
        highlight(&mut blocks, None, &scopes);
        let Block::Code(rust) = &blocks[0] else {
            panic!()
        };
        assert_eq!(rust.highlights.len(), 2);
        let keyword = scopes.iter().position(|s| s == "keyword").unwrap();
        assert!(
            rust.highlights[0]
                .iter()
                .any(|s| s.start == 0 && s.end == 2 && s.highlight.0 == keyword),
            "{:?}",
            rust.highlights
        );
        // Without a fence language and without a fallback: no highlighting.
        assert!(matches!(&blocks[1], Block::Code(c) if c.highlights.is_empty()));
    }

    #[test]
    fn c_and_cpp_fences_resolve_including_c_plus_plus() {
        use flux_syntax::{GrammarSource, LanguageConfig, Precedence};
        let lang = |name: &str, extensions: &[&str], aliases: &[&str]| LanguageConfig {
            name: name.into(),
            display_name: name.to_uppercase(),
            extensions: extensions.iter().map(|s| s.to_string()).collect(),
            file_names: Vec::new(),
            file_patterns: Vec::new(),
            aliases: aliases.iter().map(|s| s.to_string()).collect(),
            grammar: GrammarSource::Builtin("json".into()),
            highlights: String::new(),
            injections: String::new(),
            precedence: Precedence::LastPattern,
        };
        flux_syntax::register(
            "test.cpp-fences",
            vec![
                lang("c", &["c"], &[]),
                lang(
                    "cpp",
                    &["cpp", "cc", "cxx", "c++", "hpp", "h"],
                    &["c++", "cc", "cxx", "hpp", "h"],
                ),
            ],
        );
        let parsed_lang = |fence: &str| {
            let blocks = parse(&format!("```{fence}\nint x = 1;\n```"));
            let Block::Code(code) = &blocks[0] else {
                panic!()
            };
            code.language
                .as_deref()
                .and_then(fence_language)
                .map(|l| l.name().to_string())
        };
        assert_eq!(parsed_lang("c").as_deref(), Some("c"));
        assert_eq!(parsed_lang("cpp").as_deref(), Some("cpp"));
        assert_eq!(parsed_lang("c++").as_deref(), Some("cpp"));
        assert_eq!(parsed_lang("C++").as_deref(), Some("cpp"));
        assert_eq!(parsed_lang("cc").as_deref(), Some("cpp"));
        assert_eq!(parsed_lang("cxx").as_deref(), Some("cpp"));
        assert_eq!(parsed_lang("hpp").as_deref(), Some("cpp"));
        assert_eq!(parsed_lang("h").as_deref(), Some("cpp"));
        flux_syntax::unregister("test.cpp-fences");
    }
}
