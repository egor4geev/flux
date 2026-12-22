use std::fmt;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

use tree_sitter::Query;

use crate::model::injection::InjectionQuery;
use crate::model::language::{GrammarSource, Language, disable_property_patterns, load_grammar};
use crate::services::stores::StorePool;
use crate::{LanguageConfig, Precedence};

/// Why a language stopped being parsed: its grammar's parse never returned.
const HUNG: &str = "the grammar stopped responding";

impl Language {
    pub(crate) fn new(owner: &str, config: LanguageConfig) -> Self {
        Self {
            config,
            owner: owner.to_string(),
            grammar: OnceLock::new(),
            query: OnceLock::new(),
            injections: OnceLock::new(),
            hung: AtomicBool::new(false),
            stores: StorePool::default(),
        }
    }

    /// The pool of parsers of its WebAssembly grammar ([`crate::services::stores`]).
    pub(crate) fn stores(&self) -> &StorePool {
        &self.stores
    }

    /// The key: "rust", "tsx".
    pub fn name(&self) -> &str {
        &self.config.name
    }

    /// Human-readable name: "Rust", "TypeScript".
    pub fn display_name(&self) -> &str {
        &self.config.display_name
    }

    /// The plugin that registered the language.
    pub fn owner(&self) -> &str {
        &self.owner
    }

    pub fn config(&self) -> &LanguageConfig {
        &self.config
    }

    /// The grammar is a plugin's WebAssembly module (not compiled into Flux): it is never parsed
    /// on the UI thread, and each parse runs on a thread of its own ([`crate::services::wasm`]).
    pub fn is_wasm(&self) -> bool {
        matches!(self.config.grammar, GrammarSource::Wasm { .. })
    }

    /// The tree-sitter grammar, loaded on first access: a WebAssembly grammar is compiled then,
    /// which takes milliseconds — not on the UI thread ([`Language::loaded_grammar`] is for it).
    /// `None` if it can't be loaded: an ABI the linked tree-sitter doesn't support, a broken module
    /// ([`Language::grammar_error`] says why).
    pub fn grammar(&self) -> Option<&tree_sitter::Language> {
        self.grammar
            .get_or_init(|| load_grammar(&self.config.grammar))
            .as_ref()
            .ok()
    }

    /// The grammar if it is already loaded. Never loads it, so it can be called from the UI thread.
    pub fn loaded_grammar(&self) -> Option<&tree_sitter::Language> {
        self.grammar.get().and_then(|grammar| grammar.as_ref().ok())
    }

    /// Why the grammar can't be used: it couldn't be loaded, or a parse of it never returned;
    /// `None` while it works or hasn't been tried.
    pub fn grammar_error(&self) -> Option<&str> {
        if self.hung.load(Ordering::Relaxed) {
            return Some(HUNG);
        }
        self.grammar
            .get()
            .and_then(|grammar| grammar.as_ref().err())
            .map(String::as_str)
    }

    /// Whether the grammar is known to be unusable (tried and failed, or stuck). A language that
    /// hasn't been loaded yet is not: it may still load.
    pub fn grammar_failed(&self) -> bool {
        self.grammar_error().is_some()
    }

    /// A parse of the grammar outlived its limit: it is not parsed any more.
    pub(crate) fn mark_hung(&self) {
        self.hung.store(true, Ordering::Relaxed);
    }

    /// The highlighting query; it is compiled on first access, which takes up to ~20 ms, so it is
    /// better not to do that on the UI thread. `None` if the grammar failed to load or the query
    /// failed to compile.
    pub fn query(&self) -> Option<&Query> {
        self.query
            .get_or_init(|| {
                let grammar = self.grammar()?;
                let mut query = Query::new(grammar, &self.config.highlights).ok()?;
                disable_property_patterns(&mut query);
                Some(query)
            })
            .as_ref()
    }

    /// The query, if it has already been compiled. Doesn't compile or wait for another caller's
    /// compilation, so it can be called from the UI thread.
    pub fn compiled_query(&self) -> Option<&Query> {
        self.query.get().and_then(Option::as_ref)
    }

    /// Whether the language embeds others: it has an injections query.
    pub fn has_injections(&self) -> bool {
        !self.config.injections.trim().is_empty()
    }

    /// The injections query, compiled on first access (not on the UI thread, like
    /// [`Language::query`]). `None` if the language has none, or it doesn't compile.
    pub(crate) fn injections(&self) -> Option<&InjectionQuery> {
        if !self.has_injections() {
            return None;
        }
        self.injections
            .get_or_init(|| InjectionQuery::new(self.grammar()?, &self.config.injections))
            .as_ref()
    }

    /// Whether everything a parse of this language needs on the UI thread is ready: the grammar
    /// is loaded and the queries are compiled (the background parse does it).
    pub(crate) fn is_ready(&self) -> bool {
        self.loaded_grammar().is_some()
            && self.compiled_query().is_some()
            && (!self.has_injections() || self.injections.get().is_some())
    }

    /// The capture names of the highlighting query; an index in this list is the capture index.
    pub fn capture_names(&self) -> &[&str] {
        self.query().map_or(&[], Query::capture_names)
    }

    pub fn precedence(&self) -> Precedence {
        self.config.precedence
    }
}

impl fmt::Debug for Language {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Language").field(&self.config.name).finish()
    }
}

impl PartialEq for Language {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self, other)
    }
}

impl Eq for Language {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::language::{language_by_name, languages};
    use crate::standard;

    #[test]
    fn every_grammar_loads_and_every_query_compiles() {
        standard::register();
        for language in languages()
            .into_iter()
            .filter(|language| language.owner() == standard::OWNER)
        {
            assert!(
                language.grammar().is_some(),
                "{}: {:?}",
                language.name(),
                language.grammar_error()
            );
            assert!(language.query().is_some(), "{}: query", language.name());
            assert!(!language.capture_names().is_empty(), "{}", language.name());
        }
    }

    #[test]
    fn display_names_are_set() {
        standard::register();
        for language in languages()
            .into_iter()
            .filter(|language| language.owner() == standard::OWNER)
        {
            assert!(!language.display_name().is_empty(), "{}", language.name());
        }
        assert_eq!(
            language_by_name("typescript").unwrap().display_name(),
            "TypeScript"
        );
    }

    #[test]
    fn language_is_shareable_between_threads() {
        fn assert_sync<T: Sync + Send>() {}
        assert_sync::<Language>();
        standard::register();
        let language = language_by_name("rust").unwrap();
        let compiled = std::thread::spawn(move || language.query().is_some());
        assert!(compiled.join().unwrap());
    }
}
