//! Public contracts of `flux-run`.

mod enums {
    pub(super) mod config_source;
    pub(super) mod run_error;
    pub(super) mod run_kind;
    pub(super) mod run_language;
    pub(super) mod run_state;
    pub(super) mod target_kind;
    pub(super) mod test_event;
    pub(super) mod test_filter;
    pub(super) mod test_runner;
    pub(super) mod test_status;
}

mod structs {
    pub(super) mod file_targets;
    pub(super) mod run_config;
    pub(super) mod run_debug;
    pub(super) mod run_file;
    pub(super) mod run_spec;
    pub(super) mod run_target;
    pub(super) mod source_place;
    pub(super) mod test_command;
    pub(super) mod test_counts;
    pub(super) mod test_id;
    pub(super) mod test_launch;
    pub(super) mod test_result;
    pub(super) mod test_row;
}

mod implementations {
    mod file_targets;
    pub(super) mod name_template;
    mod run_config;
    mod run_error;
    mod run_kind;
    mod run_target;
    mod test_counts;
    mod test_id;
    mod test_runner;
}

pub use enums::config_source::ConfigSource;
pub use enums::run_error::RunError;
pub use enums::run_kind::RunKind;
pub use enums::run_language::RunLanguage;
pub use enums::run_state::RunState;
pub use enums::target_kind::TargetKind;
pub use enums::test_event::TestEvent;
pub use enums::test_filter::TestFilter;
pub use enums::test_runner::TestRunner;
pub use enums::test_status::TestStatus;
pub(crate) use implementations::name_template::fixed_parts;
pub use structs::file_targets::FileTargets;
pub use structs::run_config::RunConfig;
pub use structs::run_debug::RunDebug;
pub use structs::run_file::RunFile;
pub use structs::run_spec::RunSpec;
pub use structs::run_target::RunTarget;
pub use structs::source_place::SourcePlace;
pub use structs::test_command::TestCommand;
pub use structs::test_counts::TestCounts;
pub use structs::test_id::TestId;
pub use structs::test_launch::TestLaunch;
pub use structs::test_result::TestResult;
pub use structs::test_row::TestRow;
