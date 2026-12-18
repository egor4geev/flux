//! The WebAssembly stores of the parsers: pooled by language, counted for the memory report
//! (release 0.9.0).
//!
//! A parser of a WebAssembly grammar needs a store, and a store costs ≈ 1.15 MB: it holds an
//! instance of the grammar with its tables. A store used to live with each tab (and one more with
//! each tab's embedded layers): 30 tabs of a plugin's Rust grammar kept 30 stores. Now each
//! WebAssembly language has a pool ([`StorePool`]): a parse — of a document or of an embedded
//! layer — takes a parser with its store from its language's pool and gives it back when it ends;
//! the pool keeps [`IDLE_STORES`] of them between parses and lets the rest go. Parses that run at
//! the same time (a start that parses many tabs) get stores of their own, which go when they end.
//!
//! A [`GrammarParser`] carries its store's [`StoreCount`] beside it — into a [`crate::ParseJob`]
//! on another thread and back — so a store is counted exactly while it lives. What a store takes
//! can't be read: [`STORE_ESTIMATE`] is a measured average.

use std::ops::{Deref, DerefMut};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};

use tree_sitter::{Parser, WasmStore};

use crate::language::Language;

/// About what a store takes: measured 2026-12-17 (a tab with the Rust grammar of a plugin costs
/// ≈ 1.35 MB, with a grammar built into Flux ≈ 0.2 MB). An estimate, not a count.
pub const STORE_ESTIMATE: u64 = 1_150_000;

/// How many parsers with their stores a WebAssembly language keeps between parses. One is enough
/// for typing in a tab (its parses go one after another); a second parse at the same time makes a
/// store for itself, microseconds, and it goes when that parse ends.
pub const IDLE_STORES: usize = 1;

/// A live store.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GrammarStore {
    /// The WebAssembly language it has loaded (a pooled store loads only its own).
    pub language: String,
    /// It is parsing now; otherwise it waits in its language's pool.
    pub busy: bool,
}

/// The stores alive now.
pub fn grammar_stores() -> Vec<GrammarStore> {
    registry()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .iter()
        .map(|(_, store)| store.clone())
        .collect()
}

fn registry() -> &'static Mutex<Vec<(u64, GrammarStore)>> {
    static STORES: OnceLock<Mutex<Vec<(u64, GrammarStore)>>> = OnceLock::new();
    STORES.get_or_init(Default::default)
}

/// A store in the registry; dropped with the store's parser, it leaves.
pub(crate) struct StoreCount {
    key: u64,
}

impl StoreCount {
    fn new(language: &str) -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let key = NEXT.fetch_add(1, Ordering::Relaxed);
        let store = GrammarStore {
            language: language.to_string(),
            busy: true,
        };
        registry()
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push((key, store));
        StoreCount { key }
    }

    /// The store went to work (a parse took it) or back to its pool.
    fn set_busy(&self, busy: bool) {
        let mut stores = registry().lock().unwrap_or_else(|e| e.into_inner());
        if let Some((_, store)) = stores.iter_mut().find(|(key, _)| *key == self.key) {
            store.busy = busy;
        }
    }
}

impl Drop for StoreCount {
    fn drop(&mut self) {
        registry()
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .retain(|(key, _)| *key != self.key);
    }
}

/// A parser and the count of its store, if it has one: they live and travel together.
#[derive(Default)]
pub(crate) struct GrammarParser {
    parser: Parser,
    store: Option<StoreCount>,
}

impl GrammarParser {
    /// Gives the parser a new store for the WebAssembly `language` (a previous one goes with its
    /// count).
    fn set_store(&mut self, store: WasmStore, language: &str) -> bool {
        if self.parser.set_wasm_store(store).is_err() {
            return false;
        }
        self.store = Some(StoreCount::new(language));
        true
    }

    /// It has a store for WebAssembly grammars.
    #[cfg(test)]
    pub(crate) fn has_store(&self) -> bool {
        self.store.is_some()
    }

    /// Which store it has (a key of the registry); `None` without one.
    #[cfg(test)]
    pub(crate) fn store_key(&self) -> Option<u64> {
        Some(self.store.as_ref()?.key)
    }
}

/// The parsers of one WebAssembly language waiting for a parse, each with a store that has loaded
/// only this language. Lives in its [`Language`]: a plugin reloaded or removed makes a new language
/// (or none), and its pool goes with the old one.
#[derive(Default)]
pub(crate) struct StorePool {
    idle: Mutex<Vec<GrammarParser>>,
}

impl StorePool {
    /// A parser of `language` (a WebAssembly one) with its store: a waiting one, or a new one.
    /// `None` if a store can't be made or the grammar doesn't load. Not on the UI thread: the
    /// grammar may still be loading, and a new store instantiates it.
    pub(crate) fn take(&self, language: &Language) -> Option<GrammarParser> {
        let waiting = self.idle.lock().unwrap_or_else(|e| e.into_inner()).pop();
        if let Some(parser) = waiting {
            if let Some(store) = &parser.store {
                store.set_busy(true);
            }
            return Some(parser);
        }
        let grammar = language.grammar()?;
        let mut parser = GrammarParser::default();
        let store = crate::wasm::new_store().ok()?;
        if !parser.set_store(store, language.name()) {
            return None;
        }
        parser.set_language(grammar).ok()?;
        Some(parser)
    }

    /// A parse with `parser` ended: it waits for the next one, or goes with its store if
    /// [`IDLE_STORES`] are waiting already. A parse that stopped halfway (a failed one) is forgotten,
    /// and an embedded layer's ranges are, too: the next parse may be of a whole document.
    pub(crate) fn give_back(&self, mut parser: GrammarParser) {
        parser.reset();
        if parser.set_included_ranges(&[]).is_err() {
            return;
        }
        let mut idle = self.idle.lock().unwrap_or_else(|e| e.into_inner());
        if idle.len() >= IDLE_STORES {
            return;
        }
        if let Some(store) = &parser.store {
            store.set_busy(false);
        }
        idle.push(parser);
    }

    /// The stores of the parsers that wait (keys of the registry).
    #[cfg(test)]
    pub(crate) fn waiting_keys(&self) -> Vec<u64> {
        let idle = self.idle.lock().unwrap_or_else(|e| e.into_inner());
        idle.iter().filter_map(GrammarParser::store_key).collect()
    }
}

impl Deref for GrammarParser {
    type Target = Parser;

    fn deref(&self) -> &Parser {
        &self.parser
    }
}

impl DerefMut for GrammarParser {
    fn deref_mut(&mut self) -> &mut Parser {
        &mut self.parser
    }
}
