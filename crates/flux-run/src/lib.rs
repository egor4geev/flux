//! Run configurations, project target auto-detection, `.flux/run.toml` storage and runs of tests,
//! without UI.
//!
//! Layers:
//! - [`api`] — shared contracts (`RunConfig`, `RunKind`, `ConfigSource`, `RunLanguage`, `RunState`,
//!   `RunSpec`, `RunFile`, `RunError`), what can be run in a file (`RunTarget`), and the tests of a
//!   run (`TestId`, `TestEvent`, `TestLaunch`).
//! - `model` — pure configuration parsing/serialization, target auto-detectors, command resolution;
//!   for tests: the marks in the code ([`detect_targets`]), the way to start a runner
//!   ([`test_launch`]), what it prints read into events, and what is known of a run ([`TestRun`]).
//! - `services` — the process of a run of tests ([`TestProcess`]).
//!
//! A program that isn't tests runs in a terminal of the window ([`terminal_command`]). A run of
//! tests: [`test_launch`] recognizes the runner in a configuration, [`TestProcess`] starts
//! it and sends [`TestEvent`]s, [`TestRun`] keeps them for the window.

pub mod api;
mod model {
    pub mod command;
    pub mod config;
    pub mod detect;
    pub mod launch;
    pub(crate) mod manifests;
    pub(crate) mod parsing;
    mod source;
    pub mod targets;
    pub mod test_run;
}
mod services {
    pub mod test_process;
}

pub use api::{
    ConfigSource, FileTargets, RunConfig, RunDebug, RunError, RunFile, RunKind, RunLanguage,
    RunSpec, RunState, RunTarget, SourcePlace, TargetKind, TestCommand, TestCounts, TestEvent,
    TestFilter, TestId, TestLaunch, TestResult, TestRow, TestRunner, TestStatus,
};
pub use model::command::{login_shell_command, resolve_spec, split_command_line, terminal_command};
pub use model::config::{
    MAX_RUN_TOML_BYTES, RUN_CONFIG_REL_PATH, load_project_file, parse_toml, read_project_raw,
    render_single_toml_preview, save_project_file, serialize_toml,
};
pub use model::detect::{detect_project, load_all};
pub use model::launch::{test_command, test_launch};
pub use model::parsing::clean;
pub use model::targets::{detect_targets, may_have_targets};
pub use model::test_run::{
    Failure, FailureSnapshot, OutputLog, TestRun, TestStatuses, failure_snapshot, locate_test,
};
pub use services::test_process::TestProcess;
