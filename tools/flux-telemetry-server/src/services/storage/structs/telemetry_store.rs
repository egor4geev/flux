use std::sync::Mutex;

use rusqlite::Connection;

/// Thread-safe handle to the embedded SQLite WAL telemetry database.
pub struct TelemetryStore {
    pub(in crate::services::storage) conn: Mutex<Connection>,
}
