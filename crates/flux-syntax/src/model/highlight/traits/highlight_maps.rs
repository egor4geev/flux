use std::sync::Arc;

use crate::model::highlight::HighlightMap;
use crate::model::language::Language;

/// The capture → scope maps a highlighting needs: the document language's, and those of the
/// languages embedded in it ([`Syntax::languages`](crate::Syntax::languages)). A single
/// [`HighlightMap`] is the maps of a document without injections.
pub trait HighlightMaps {
    /// The map of `language`, if there is one.
    fn map_for(&self, language: &Arc<Language>) -> Option<&HighlightMap>;
}
