use std::sync::Arc;

use crate::services::client::Shared;

/// Cancels a request whose future is dropped before the response: forgets the callback and tells
/// the server. A no-op once the response has arrived.
pub(in crate::services::client) struct CancelOnDrop {
    pub(in crate::services::client) shared: Arc<Shared>,
    pub(in crate::services::client) id: Option<i64>,
}
