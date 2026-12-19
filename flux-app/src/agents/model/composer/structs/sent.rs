use crate::agents::model::composer::Returned;

/// A message as the field held it when it went to the session.
pub(in crate::agents) struct Sent {
    /// What the session got: with the subagent's request and the plugin's attachments.
    pub(in crate::agents) message: String,
    pub(in crate::agents) returned: Returned,
}
