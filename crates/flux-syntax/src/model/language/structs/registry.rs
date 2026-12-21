use std::sync::Arc;

use crate::model::language::Language;

/// The registered languages by owner, in the order owners were first registered.
pub(in crate::model::language) struct Registry {
    pub(in crate::model::language) owners: Vec<(String, Vec<Arc<Language>>)>,
    pub(in crate::model::language) generation: u64,
}
