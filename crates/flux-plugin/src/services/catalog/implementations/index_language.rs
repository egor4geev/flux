use crate::services::catalog::IndexLanguage;

impl IndexLanguage {
    /// The longest of the language's patterns that matches `file_name`.
    pub(in crate::services::catalog) fn pattern_for(&self, file_name: &str) -> Option<&str> {
        self.file_patterns
            .iter()
            .filter(|pattern| flux_platform::glob::glob_matches(pattern, file_name))
            .max_by_key(|pattern| pattern.chars().count())
            .map(String::as_str)
    }
}
