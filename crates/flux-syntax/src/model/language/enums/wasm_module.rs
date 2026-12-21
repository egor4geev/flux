#[cfg(doc)]
use crate::model::language::register;
use std::sync::Arc;

/// The module of a WebAssembly grammar. A plugin's grammar on disk is read only while it compiles
/// (release 0.9.0, heap profile: kept in memory, a grammar took 1–2 MB for the whole session,
/// ~13 MB with ten language plugins).
#[derive(Clone, PartialEq)]
pub enum WasmModule {
    /// In memory.
    Bytes(Arc<[u8]>),
    /// Built into Flux (a bundled plugin's file).
    Static(&'static [u8]),
    /// A file, with the length and a hash of its bytes when the plugin was read: a language whose
    /// file changed (a plugin rebuilt or updated in place) is a new language, compiled anew
    /// ([`register`] keeps a language only while its config is unchanged).
    File {
        path: std::path::PathBuf,
        len: usize,
        hash: u64,
    },
}
