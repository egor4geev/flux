use std::ops::{Deref, DerefMut};

use tree_sitter::{Parser, WasmStore};

use crate::services::stores::{GrammarParser, StoreCount};

impl GrammarParser {
    /// Gives the parser a new store for the WebAssembly `language` (a previous one goes with its
    /// count).
    pub(in crate::services::stores) fn set_store(
        &mut self,
        store: WasmStore,
        language: &str,
    ) -> bool {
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
