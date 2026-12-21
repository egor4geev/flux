use std::sync::Arc;

use crate::runtime::{EventSender, InstanceRole};

pub(in crate::services::host::tasks) struct SourceInstance {
    pub(in crate::services::host::tasks) token: u64,
    pub(in crate::services::host::tasks) plugin: Arc<str>,
    /// The plugin's name, for the asker's errors: "Yandex Tracker didn't answer in a minute".
    pub(in crate::services::host::tasks) name: Arc<str>,
    pub(in crate::services::host::tasks) role: InstanceRole,
    pub(in crate::services::host::tasks) events: EventSender,
}
