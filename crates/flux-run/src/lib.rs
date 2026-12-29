//! Run configurations, project target auto-detection, `.flux/run.toml` storage, and process
//! execution without UI.
//!
//! Layers:
//! - [`api`] — shared contracts (`RunConfig`, `RunKind`, `ConfigSource`, `RunLanguage`, `RunState`,
//!   `RunEvent`, `RunSpec`, `RunFile`, `RunError`).
//! - `model` — pure configuration parsing/serialization, target auto-detectors, command resolution.
//! - `services` — process runner with safe stop/restart and lossy output streaming.

pub mod api;
mod model {
    pub mod command;
    pub mod config;
    pub mod detect;
}
mod services {
    pub mod runner;
}

pub use api::{
    ConfigSource, RunConfig, RunError, RunEvent, RunFile, RunKind, RunLanguage, RunSpec, RunState,
};
pub use model::command::{login_shell_command, resolve_spec, split_command_line, terminal_command};
pub use model::config::{
    MAX_RUN_TOML_BYTES, RUN_CONFIG_REL_PATH, load_project_file, parse_toml, read_project_raw,
    render_single_toml_preview, save_project_file, serialize_toml,
};
pub use model::detect::{detect_project, load_all};
pub use services::runner::RunHandle;
