/// A kind of exceptions the adapter can stop at.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExceptionFilter {
    /// The adapter's name for it.
    pub id: String,
    /// The adapter's words for people: `Uncaught Exceptions`.
    pub label: String,
    /// The adapter would have it on.
    pub on: bool,
}
