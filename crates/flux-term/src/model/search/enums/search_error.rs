#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SearchError {
    /// The regular expression doesn't compile; a single short line for the UI.
    InvalidRegex(String),
}
