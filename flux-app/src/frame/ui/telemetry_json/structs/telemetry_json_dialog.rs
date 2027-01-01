use flux_base::telemetry::TelemetryStatus;
use gpui::{FocusHandle, ScrollHandle};

use crate::base::components as ui;

/// Modal sheet inspecting the last telemetry payload sent from this Flux installation.
pub(crate) struct TelemetryJsonDialog {
    pub(in crate::frame::ui::telemetry_json) focus_handle: FocusHandle,
    pub(in crate::frame::ui::telemetry_json) scroll: ScrollHandle,
    pub(in crate::frame::ui::telemetry_json) copied: ui::Copied,
    pub(in crate::frame::ui::telemetry_json) status: TelemetryStatus,
    pub(in crate::frame::ui::telemetry_json) pretty_json: Option<String>,
    pub(in crate::frame::ui::telemetry_json) payload_schema_version: Option<u64>,
    pub(in crate::frame::ui::telemetry_json) payload_channel: Option<String>,
}
