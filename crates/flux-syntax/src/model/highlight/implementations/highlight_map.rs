use std::collections::HashMap;
use std::sync::Arc;

use crate::Highlight;
use crate::model::highlight::{HighlightMap, HighlightMaps, resolve};
use crate::model::language::Language;

impl HighlightMap {
    /// `scopes` are the theme scopes. A capture name is looked up in full first, then by falling
    /// back along the dots: `function.method.builtin` → `function.method` → `function`. A capture
    /// with no match is not highlighted and does not take part in overlap resolution. Names that
    /// start with `_` are internal and are never highlighted.
    ///
    /// Needs the language's compiled query: if there is none yet, compiles it (up to ~20 ms).
    /// Convenient to build after the first [`ParseResult`](crate::ParseResult): by then the
    /// background [`ParseJob::run`](crate::ParseJob::run) has compiled the query.
    pub fn new(language: &Arc<Language>, scopes: &[impl AsRef<str>]) -> Self {
        Self::build(language, language.capture_names(), scopes)
    }

    /// Like [`HighlightMap::new`], but only if the language's query is already compiled (for
    /// example, by a background [`ParseJob::run`](crate::ParseJob::run)); otherwise `None`. Never
    /// compiles the query; intended for the UI thread.
    pub fn try_new(language: &Arc<Language>, scopes: &[impl AsRef<str>]) -> Option<Self> {
        let query = language.compiled_query()?;
        Some(Self::build(language, query.capture_names(), scopes))
    }

    fn build(language: &Arc<Language>, capture_names: &[&str], scopes: &[impl AsRef<str>]) -> Self {
        let mut index = HashMap::with_capacity(scopes.len());
        for (i, scope) in scopes.iter().enumerate() {
            index.entry(scope.as_ref()).or_insert(Highlight(i));
        }
        let by_capture = capture_names
            .iter()
            .map(|name| resolve(name, &index))
            .collect();
        Self {
            language: language.clone(),
            by_capture,
        }
    }

    pub fn language(&self) -> &Arc<Language> {
        &self.language
    }

    /// The scope for the capture with index `capture`.
    pub fn get(&self, capture: u32) -> Option<Highlight> {
        self.by_capture.get(capture as usize).copied().flatten()
    }
}

impl HighlightMaps for HighlightMap {
    fn map_for(&self, language: &Arc<Language>) -> Option<&HighlightMap> {
        Arc::ptr_eq(&self.language, language).then_some(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::language::language_by_name;

    #[test]
    fn map_follows_query_capture_order() {
        crate::standard::register();
        let rust = language_by_name("rust").unwrap();
        let map = HighlightMap::new(
            &rust,
            &["keyword", "function", "function.method", "keyword"],
        );
        let names = rust.capture_names();
        for (i, name) in names.iter().enumerate() {
            let expected = match *name {
                "keyword" => Some(Highlight(0)),
                "function.method" => Some(Highlight(2)),
                n if n.starts_with("function") => Some(Highlight(1)),
                _ => None,
            };
            assert_eq!(map.get(i as u32), expected, "{name}");
        }
        assert_eq!(map.get(names.len() as u32 + 5), None);
    }
}
