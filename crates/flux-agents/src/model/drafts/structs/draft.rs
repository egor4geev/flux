use crate::model::drafts::DraftKey;

/// A message being written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Draft {
    pub(crate) key: DraftKey,
    pub(crate) text: String,
    /// When it was last changed, in seconds: too many — the oldest go.
    pub(crate) at: i64,
}
