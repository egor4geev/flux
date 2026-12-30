use std::time::Instant;

/// The email with the code, as the server told of it.
#[derive(Clone, Debug)]
pub(in crate::frame::model::membership) struct SentCode {
    /// The address with its letters hidden.
    pub(in crate::frame::model::membership) hint: String,
    /// It isn't the first one to this address.
    pub(in crate::frame::model::membership) again: bool,
    pub(in crate::frame::model::membership) expires_at: Instant,
}
