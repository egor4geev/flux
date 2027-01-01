use crate::api::*;
use std::{collections::HashMap, path::PathBuf};
#[derive(Default)]
pub(in crate::services::session) struct Points {
    pub(in crate::services::session) sent: HashMap<PathBuf, Vec<Breakpoint>>,
    pub(in crate::services::session) ids: HashMap<i64, Vec<BreakpointId>>,
    pub(in crate::services::session) latest: HashMap<PathBuf, u64>,
}
