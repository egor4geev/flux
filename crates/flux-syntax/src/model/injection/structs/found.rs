use std::sync::Arc;

use crate::model::injection::Part;
use crate::model::language::Language;

/// A match turned into an injection.
pub(in crate::model::injection) struct Found {
    pub(in crate::model::injection) language: Arc<Language>,
    pub(in crate::model::injection) combined: Option<usize>,
    pub(in crate::model::injection) part: Part,
}
