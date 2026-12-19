use std::sync::Arc;
use std::sync::mpsc::Sender;

use crate::services::host::tasks::Answer;

/// A query in progress: the plugins that haven't answered yet, and where the answers go.
pub(in crate::services::host::tasks) struct Pending {
    pub(in crate::services::host::tasks) waiting: Vec<Arc<str>>,
    pub(in crate::services::host::tasks) answers: Sender<Answer>,
}
