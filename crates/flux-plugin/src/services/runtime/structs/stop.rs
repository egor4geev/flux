/// Why the plugin stopped: a line and the whole story.
pub(in crate::services::runtime) struct Stop {
    pub(in crate::services::runtime) error: String,
    pub(in crate::services::runtime) details: String,
}
