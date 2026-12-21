/// Loads a grammar compiled into Flux.
type LoadGrammar = fn() -> tree_sitter::Language;

/// The grammars compiled into Flux, by name: JavaScript and TypeScript come with Flux (the bundled
/// plugin `flux.javascript`); every other language is a plugin with a WebAssembly grammar.
static BUILTIN_GRAMMARS: &[(&str, LoadGrammar)] = &[
    ("javascript", || tree_sitter_javascript::LANGUAGE.into()),
    ("typescript", || {
        tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into()
    }),
    ("tsx", || tree_sitter_typescript::LANGUAGE_TSX.into()),
];

/// The native grammars of the test languages ([`crate::standard`]): only in builds of the tests.
#[cfg(feature = "standard-languages")]
static STANDARD_GRAMMARS: &[(&str, LoadGrammar)] = &[
    ("rust", || tree_sitter_rust::LANGUAGE.into()),
    ("toml", || tree_sitter_toml_ng::LANGUAGE.into()),
    ("json", || tree_sitter_json::LANGUAGE.into()),
    ("markdown", || tree_sitter_md::LANGUAGE.into()),
    ("yaml", || tree_sitter_yaml::LANGUAGE.into()),
    ("bash", || tree_sitter_bash::LANGUAGE.into()),
    ("python", || tree_sitter_python::LANGUAGE.into()),
    ("go", || tree_sitter_go::LANGUAGE.into()),
];

#[cfg(not(feature = "standard-languages"))]
static STANDARD_GRAMMARS: &[(&str, LoadGrammar)] = &[];

/// A grammar compiled into Flux.
pub fn builtin_grammar(name: &str) -> Option<tree_sitter::Language> {
    BUILTIN_GRAMMARS
        .iter()
        .chain(STANDARD_GRAMMARS)
        .find(|(builtin, _)| *builtin == name)
        .map(|(_, load)| load())
}

/// The names of the grammars compiled into Flux.
pub fn builtin_grammar_names() -> Vec<&'static str> {
    BUILTIN_GRAMMARS
        .iter()
        .chain(STANDARD_GRAMMARS)
        .map(|(name, _)| *name)
        .collect()
}
