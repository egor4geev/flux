//! The WebAssembly stores of the parsers, counted for the memory report (release 0.9.0).
//!
//! A parser of a WebAssembly grammar needs a store: each tab's parser has one, and each tab's
//! parser of embedded layers has one more, holding every WebAssembly language it has parsed. A
//! [`GrammarParser`] carries its store's [`StoreCount`] beside it — into a [`crate::ParseJob`] on
//! another thread and back — so a store is counted exactly while it lives. What a store takes
//! can't be read: [`STORE_ESTIMATE`] is a measured average.

use std::ops::{Deref, DerefMut};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};

use tree_sitter::{Parser, WasmStore};

/// About what a store takes: measured 2026-12-17 (a tab with the Rust grammar of a plugin costs
/// ≈ 1.35 MB, with a grammar built into Flux ≈ 0.2 MB). An estimate, not a count.
pub const STORE_ESTIMATE: u64 = 1_150_000;

/// Whose a store is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StoreKind {
    /// The parser of a document (a tab).
    Document,
    /// The parser of a document's embedded layers: a Markdown code block, an HTML `<script>`.
    Layers,
}

/// A live store.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GrammarStore {
    pub kind: StoreKind,
    /// The WebAssembly languages it has loaded, in order.
    pub languages: Vec<String>,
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
    languages: Vec<String>,
}

impl StoreCount {
    fn new(kind: StoreKind) -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let key = NEXT.fetch_add(1, Ordering::Relaxed);
        let store = GrammarStore {
            kind,
            languages: Vec::new(),
        };
        registry()
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push((key, store));
        StoreCount {
            key,
            languages: Vec::new(),
        }
    }

    /// The store has loaded `language` (once is enough to note it).
    fn loaded(&mut self, language: &str) {
        if self.languages.iter().any(|known| known == language) {
            return;
        }
        self.languages.push(language.to_string());
        let mut stores = registry().lock().unwrap_or_else(|e| e.into_inner());
        if let Some((_, store)) = stores.iter_mut().find(|(key, _)| *key == self.key) {
            store.languages = self.languages.clone();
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
    /// Gives the parser a new store (a previous one goes with its count).
    pub(crate) fn set_store(&mut self, store: WasmStore, kind: StoreKind) -> bool {
        if self.parser.set_wasm_store(store).is_err() {
            return false;
        }
        self.store = Some(StoreCount::new(kind));
        true
    }

    /// It has a store for WebAssembly grammars.
    pub(crate) fn has_store(&self) -> bool {
        self.store.is_some()
    }

    /// Which store it has (a key of the registry); `None` without one.
    #[cfg(test)]
    pub(crate) fn store_key(&self) -> Option<u64> {
        Some(self.store.as_ref()?.key)
    }

    /// Whose its store is; `None` without one.
    #[cfg(test)]
    pub(crate) fn store_kind(&self) -> Option<StoreKind> {
        let key = self.store.as_ref()?.key;
        let stores = registry().lock().unwrap_or_else(|e| e.into_inner());
        stores
            .iter()
            .find(|(known, _)| *known == key)
            .map(|(_, store)| store.kind)
    }

    /// The parser's store has loaded the WebAssembly `language`.
    pub(crate) fn loaded(&mut self, language: &str) {
        if let Some(store) = &mut self.store {
            store.loaded(language);
        }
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
