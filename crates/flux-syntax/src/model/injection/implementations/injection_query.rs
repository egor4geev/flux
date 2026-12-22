use tree_sitter::Query;

use crate::model::injection::{InjectionQuery, PatternSettings};

impl InjectionQuery {
    /// `None` if the query doesn't compile or captures no `@injection.content`.
    pub(crate) fn new(grammar: &tree_sitter::Language, source: &str) -> Option<Self> {
        let query = Query::new(grammar, source).ok()?;
        let content = query.capture_index_for_name("injection.content")?;
        let language = query.capture_index_for_name("injection.language");
        let patterns = (0..query.pattern_count())
            .map(|pattern| {
                let mut settings = PatternSettings::default();
                for property in query.property_settings(pattern) {
                    match property.key.as_ref() {
                        "injection.language" => {
                            settings.language = property.value.as_deref().map(str::to_string);
                        }
                        "injection.combined" => settings.combined = true,
                        "injection.include-children" => settings.include_children = true,
                        _ => {}
                    }
                }
                settings
            })
            .collect();
        Some(Self {
            query,
            content,
            language,
            patterns,
        })
    }
}
