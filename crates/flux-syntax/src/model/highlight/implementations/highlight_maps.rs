use std::sync::Arc;

use crate::model::highlight::{HighlightMap, HighlightMaps};
use crate::model::language::Language;

impl HighlightMaps for [HighlightMap] {
    fn map_for(&self, language: &Arc<Language>) -> Option<&HighlightMap> {
        self.iter().find(|map| Arc::ptr_eq(&map.language, language))
    }
}

impl HighlightMaps for Vec<HighlightMap> {
    fn map_for(&self, language: &Arc<Language>) -> Option<&HighlightMap> {
        self.as_slice().map_for(language)
    }
}
