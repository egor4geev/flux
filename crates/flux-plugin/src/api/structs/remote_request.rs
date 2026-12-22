//! A question a session waits on.

use crate::api::RequestKind;

/// A question a session waits on.
#[derive(Debug, Clone, PartialEq)]
pub struct RemoteRequest {
    /// The CLI's request id: the answer names it.
    pub id: String,
    pub kind: RequestKind,
}
