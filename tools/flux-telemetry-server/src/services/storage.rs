//! SQLite WAL persistence, transactional daily aggregates, retention, and online backup.

mod enums {
    pub(super) mod ingest_outcome;
    pub(super) mod storage_error;
}

mod structs {
    pub(super) mod prune_report;
    pub(super) mod telemetry_store;
}

mod implementations {
    mod exclusions;
    pub(super) mod ingest;
    pub(super) mod maintenance;
    pub(super) mod queries;
    mod reports;
    pub(super) mod schema;
    mod storage_error;
    mod telemetry_store;
}

pub use enums::ingest_outcome::IngestOutcome;
pub use enums::storage_error::StorageError;
pub use structs::prune_report::PruneReport;
pub use structs::telemetry_store::TelemetryStore;
