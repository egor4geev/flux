use flux_plugin::claude_remote::{ImageTarget, RemoteImage};
use gpui::Task;

/// Bound to the caller, the receiving service and the actual bytes at confirmation time.
pub(in crate::model::session) struct RemotePhoto {
    pub(in crate::model::session) request: String,
    pub(in crate::model::session) session: String,
    pub(in crate::model::session) target: ImageTarget,
    pub(in crate::model::session) image: Option<RemoteImage>,
    pub(in crate::model::session) _prepare: Task<()>,
}
