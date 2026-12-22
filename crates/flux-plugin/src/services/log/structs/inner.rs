use std::collections::VecDeque;
use std::path::PathBuf;

use crate::api::LogLine;

#[derive(Default)]
pub(in crate::services::log) struct Inner {
    pub(in crate::services::log) lines: VecDeque<LogLine>,
    pub(in crate::services::log) file: Option<PathBuf>,
}
