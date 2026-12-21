use std::collections::BTreeMap;

use crate::model::services::Member;

#[derive(Default)]
pub(in crate::model::services) struct Members {
    pub(in crate::model::services) service: Option<Member>,
    /// By window id.
    pub(in crate::model::services) windows: BTreeMap<u64, Member>,
}
