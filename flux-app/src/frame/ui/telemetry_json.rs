//! Modal dialog showing the last sent telemetry v2 JSON payload (Settings → System).

/// The structs, one per file.
mod structs {
    pub(super) mod telemetry_json_dialog;
}

/// Methods, trait implementations and free functions.
mod implementations {
    pub(super) mod telemetry_json_dialog;
}

pub(crate) use implementations::telemetry_json_dialog::{effective_status, open_telemetry_json};
pub(crate) use structs::telemetry_json_dialog::TelemetryJsonDialog;
