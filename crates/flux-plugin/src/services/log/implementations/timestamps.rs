//! The time of a log line in the log file.

use std::time::SystemTime;

/// Seconds since the epoch with milliseconds: a log line's time in the file.
pub(in crate::services::log) fn stamp(time: SystemTime) -> String {
    let since = time
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default();
    format!("{}.{:03}", since.as_secs(), since.subsec_millis())
}
