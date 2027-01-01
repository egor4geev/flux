use crate::model::settings::EditorSettings;

impl Default for EditorSettings {
    fn default() -> Self {
        Self {
            soft_wrap_files: ["*.md", "*.txt", "*.rst", "*.adoc"]
                .map(String::from)
                .to_vec(),
            soft_wrap_indent: true,
            soft_wrap_extra_indent: 0,
            soft_wrap_signs_current_line_only: true,
            close_brackets_and_quotes: true,
            debug_values: true,
        }
    }
}
