use crate::services::grep::GrepOptions;

impl Default for GrepOptions {
    fn default() -> Self {
        Self {
            max_matches: 10_000,
            max_line_chars: 300,
            max_file_bytes: 10 * 1024 * 1024,
            files: None,
        }
    }
}
