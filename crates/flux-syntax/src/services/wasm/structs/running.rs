use std::sync::Weak;
use std::time::Instant;

use crate::model::language::Language;

/// A parse in progress, watched.
pub(in crate::services::wasm) struct Running {
    pub(in crate::services::wasm) id: u64,
    pub(in crate::services::wasm) deadline: Instant,
    pub(in crate::services::wasm) language: Weak<Language>,
}
