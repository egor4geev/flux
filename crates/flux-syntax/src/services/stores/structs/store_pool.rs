use std::sync::Mutex;

use crate::services::stores::GrammarParser;

/// The parsers of one WebAssembly language waiting for a parse, each with a store that has loaded
/// only this language. Lives in its [`Language`]: a plugin reloaded or removed makes a new language
/// (or none), and its pool goes with the old one.
#[derive(Default)]
pub(crate) struct StorePool {
    pub(in crate::services::stores) idle: Mutex<Vec<GrammarParser>>,
}
