/// A single watching instance, pinned across a user's decision to share an image.
pub struct ImageTarget {
    pub(in crate::model::claude_remote) token: u64,
}
