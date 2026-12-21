use crate::model::composer::Returned;

/// A message as the field held it when it went to the session.
pub(crate) struct Sent {
    /// What the session got: with the subagent's request and the plugin's attachments.
    pub(crate) message: String,
    pub(crate) returned: Returned,
}
