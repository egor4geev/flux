/// Why `settings.json` can't be read: the JSON parser's message and where it stopped (1-based; 0
/// — the file itself couldn't be read).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileError {
    pub message: String,
    pub line: usize,
    pub column: usize,
}
