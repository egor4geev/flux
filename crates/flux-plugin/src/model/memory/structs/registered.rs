use std::sync::Arc;

use crate::model::memory::{Code, Pids, Usage};
use crate::runtime::InstanceRole;

pub(in crate::model::memory) struct Registered {
    pub(in crate::model::memory) id: Arc<str>,
    pub(in crate::model::memory) name: String,
    pub(in crate::model::memory) role: InstanceRole,
    pub(in crate::model::memory) code: Code,
    pub(in crate::model::memory) usage: Arc<Usage>,
    pub(in crate::model::memory) pids: Pids,
}
