use std::sync::Arc;

use crate::runtime::InstanceRole;

/// An instance's place among its plugin's members: it leaves when dropped (the thread ended).
pub(crate) struct Membership {
    pub(in crate::model::services) plugin: Arc<str>,
    pub(in crate::model::services) role: InstanceRole,
    pub(in crate::model::services) token: u64,
}
