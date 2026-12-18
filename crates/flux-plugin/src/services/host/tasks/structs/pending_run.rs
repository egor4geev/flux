use std::sync::Arc;
use std::sync::mpsc::Sender;

use crate::api::tasks::TaskStarted;

/// A run in progress: the plugin that must answer, and where the answer goes.
pub(in crate::services::host::tasks) struct PendingRun {
    pub(in crate::services::host::tasks) plugin: Arc<str>,
    pub(in crate::services::host::tasks) answer: Sender<Result<TaskStarted, String>>,
}
