//! Typed, privacy-first telemetry v2 (ADR-049). Strictly closed enums and coarse buckets:
//! zero PII, zero arbitrary strings, zero dev/CI leakage.
mod enums {
    pub mod agent_provider;
    pub mod arch;
    pub mod block_reason;
    pub mod channel;
    pub(super) mod command;
    pub mod concurrent_agents_bucket;
    pub mod cpu_cores_bucket;
    pub mod custom_plugins_bucket;
    pub mod debug_adapter_kind;
    pub mod display_scale;
    pub mod error_reason;
    pub mod event_value;
    pub mod install_source;
    pub mod metric;
    pub mod monitors_bucket;
    pub mod operating_system;
    pub mod project_files_bucket;
    pub mod ram_bucket;
    pub mod telemetry_mode;
    pub mod theme_mode;
    pub mod tz_bucket;
    pub mod ui_locale;
    pub mod ui_scale_bucket;
}
mod traits {
    pub mod telemetry_sink;
}
mod structs {
    pub(super) mod batch;
    pub(super) mod client;
    pub mod environment_profile;
    pub mod environment_update;
    pub mod event;
    pub mod system_profile;
    pub mod telemetry_status;
}
mod implementations {
    pub(super) mod client;
    mod delivery;
    mod guard;
    pub(super) mod official_plugins;
    mod profile;
    mod queue;
    mod storage;
}
pub use enums::{
    agent_provider::AgentProvider, arch::Arch, block_reason::BlockReason, channel::Channel,
    concurrent_agents_bucket::ConcurrentAgentsBucket, cpu_cores_bucket::CpuCoresBucket,
    custom_plugins_bucket::CustomPluginsBucket, debug_adapter_kind::DebugAdapterKind,
    display_scale::DisplayScale, error_reason::ErrorReason, event_value::EventValue,
    install_source::InstallSource, metric::Metric, monitors_bucket::MonitorsBucket,
    operating_system::OperatingSystem, project_files_bucket::ProjectFilesBucket,
    ram_bucket::RamBucket, telemetry_mode::TelemetryMode, theme_mode::ThemeMode,
    tz_bucket::TzBucket, ui_locale::UiLocale, ui_scale_bucket::UiScaleBucket,
};
pub use implementations::client::{
    activity, default_share_usage, init, install_id, is_release_telemetry_compiled, last_sent_json,
    record, record_cli_error, record_crash, record_debug, record_event, record_milestone,
    record_value, reset_install_id, short_install_id, status, update_environment, update_system_ui,
};
pub use implementations::official_plugins::is_official_plugin_id;
use structs::{batch::Batch, client::Client};
pub use structs::{
    environment_profile::EnvironmentProfile, environment_update::EnvironmentUpdate, event::Event,
    system_profile::SystemProfile, telemetry_status::TelemetryStatus,
};
pub use traits::telemetry_sink::TelemetrySink;
