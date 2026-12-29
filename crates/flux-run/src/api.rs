//! Public contracts of `flux-run`.

mod enums {
    pub(super) mod config_source;
    pub(super) mod run_error;
    pub(super) mod run_event;
    pub(super) mod run_kind;
    pub(super) mod run_language;
    pub(super) mod run_state;
}

mod structs {
    pub(super) mod run_config;
    pub(super) mod run_file;
    pub(super) mod run_spec;
}

mod implementations {
    mod run_config;
    mod run_error;
    mod run_kind;
}

pub use enums::config_source::ConfigSource;
pub use enums::run_error::RunError;
pub use enums::run_event::RunEvent;
pub use enums::run_kind::RunKind;
pub use enums::run_language::RunLanguage;
pub use enums::run_state::RunState;
pub use structs::run_config::RunConfig;
pub use structs::run_file::RunFile;
pub use structs::run_spec::RunSpec;
