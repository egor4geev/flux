/// Whose message it is.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) enum DraftKey {
    /// A chat's, by the id of its session.
    Chat(String),
    /// A new chat's: an id of the draft's own.
    New(String),
}
