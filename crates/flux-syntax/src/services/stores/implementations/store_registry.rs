use std::sync::{Mutex, OnceLock};

use crate::GrammarStore;

/// About what a store takes: measured 2026-12-17 (a tab with the Rust grammar of a plugin costs
/// ≈ 1.35 MB, with a grammar built into Flux ≈ 0.2 MB). An estimate, not a count.
pub const STORE_ESTIMATE: u64 = 1_150_000;

/// The stores alive now.
pub fn grammar_stores() -> Vec<GrammarStore> {
    registry()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .iter()
        .map(|(_, store)| store.clone())
        .collect()
}

pub(in crate::services::stores) fn registry() -> &'static Mutex<Vec<(u64, GrammarStore)>> {
    static STORES: OnceLock<Mutex<Vec<(u64, GrammarStore)>>> = OnceLock::new();
    STORES.get_or_init(Default::default)
}
