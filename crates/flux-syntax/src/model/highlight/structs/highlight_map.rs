use std::sync::Arc;

use crate::Highlight;
use crate::model::language::Language;

/// The mapping "capture index → theme scope" for one language and one theme.
#[derive(Debug, Clone)]
pub struct HighlightMap {
    pub(in crate::model::highlight) language: Arc<Language>,
    pub(in crate::model::highlight) by_capture: Box<[Option<Highlight>]>,
}
