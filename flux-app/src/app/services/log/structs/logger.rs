use std::sync::OnceLock;

use crate::app::services::log::Filter;

/// The `log` crate's records into the log.
pub(in crate::app::services::log) struct Logger {
    pub(in crate::app::services::log) filter: OnceLock<Filter>,
}
