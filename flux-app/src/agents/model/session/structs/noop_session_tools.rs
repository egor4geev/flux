/// Fallback [`SessionToolHost`](crate::agents::api::SessionToolHost) used when a session has no
/// plugin host attached (e.g. history-only views and unit tests).
#[derive(Default)]
pub(in crate::agents::model::session) struct NoopSessionTools;
