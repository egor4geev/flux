/// The query could not be built, usually because of an error in the regular expression. `message`
/// is a single short line for the status in the UI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueryError {
    pub message: String,
}
