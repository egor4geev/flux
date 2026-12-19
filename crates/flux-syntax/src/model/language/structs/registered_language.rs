use std::sync::OnceLock;
use std::sync::atomic::AtomicBool;

use tree_sitter::Query;

use crate::LanguageConfig;
use crate::model::injection::InjectionQuery;
use crate::services::stores::StorePool;

pub struct Language {
    pub(in crate::model::language) config: LanguageConfig,
    /// The plugin that registered it.
    pub(in crate::model::language) owner: String,
    pub(in crate::model::language) grammar: OnceLock<Result<tree_sitter::Language, String>>,
    pub(in crate::model::language) query: OnceLock<Option<Query>>,
    pub(in crate::model::language) injections: OnceLock<Option<InjectionQuery>>,
    /// A parse of its WebAssembly grammar outlived [`crate::services::wasm::PARSE_LIMIT`]: the grammar is
    /// not parsed any more.
    pub(in crate::model::language) hung: AtomicBool,
    /// The parsers of its WebAssembly grammar waiting between parses, with their stores.
    pub(in crate::model::language) stores: StorePool,
}
