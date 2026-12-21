use crate::model::language::Language;
use crate::services::stores::{GrammarParser, StorePool};

/// How many parsers with their stores a WebAssembly language keeps between parses. One is enough
/// for typing in a tab (its parses go one after another); a second parse at the same time makes a
/// store for itself, microseconds, and it goes when that parse ends.
pub const IDLE_STORES: usize = 1;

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
        let store = crate::services::wasm::new_store().ok()?;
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
