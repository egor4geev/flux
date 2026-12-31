use serde::{Deserialize, Serialize};

use super::super::enums::config_source::ConfigSource;
use super::super::enums::run_kind::RunKind;
use super::super::enums::run_language::RunLanguage;
use super::run_debug::RunDebug;

/// A single launchable target, either auto-detected or persisted in `.flux/run.toml`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunConfig {
    /// Stable identifier within the project (e.g. `proj-...` or `auto-...`).
    pub id: String,
    /// Human-readable label shown in the Run capsule and popover.
    pub name: String,
    pub kind: RunKind,
    pub language: RunLanguage,
    pub source: ConfigSource,
    /// Short origin hint (e.g. `.flux/run.toml`, `Cargo.toml`, `package.json`).
    pub source_label: String,
    /// Executable or full command string (when `args` is empty, shell-split on launch).
    pub command: String,
    /// Explicit argument list (optional; when non-empty, `command` is the program).
    #[serde(default)]
    pub args: Vec<String>,
    /// Working directory, optionally using `${projectRoot}` or a path relative to the project root.
    #[serde(default)]
    pub cwd: Option<String>,
    /// Optional command executed before the main target (e.g. `cargo check --workspace`).
    #[serde(default)]
    pub pre_launch: Option<String>,
    /// Extra environment variables passed to the process.
    #[serde(default)]
    pub env: Vec<(String, String)>,
    /// How it is debugged, when it says so.
    #[serde(default)]
    pub debug: Option<RunDebug>,
}
