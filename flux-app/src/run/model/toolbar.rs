//! Pure state and helpers for the Run toolbar, configuration filtering, safe `.flux/run.toml`
//! persistence, and elapsed timer formatting.

mod enums {
    pub(super) mod config_fault;
    pub(super) mod editing_target;
}

mod structs {
    pub(super) mod config_book;
    pub(super) mod config_form;
    pub(super) mod config_write;
    pub(super) mod configs_written;
    pub(super) mod editor_snapshot;
    pub(super) mod env_field;
    pub(super) mod moved_config;
    pub(super) mod run_toolbar_state;
}

mod implementations {
    pub(super) mod config_book;
    #[cfg(test)]
    mod config_book_tests;
    pub(super) mod config_editor;
    pub(super) mod config_form;
    mod moved_config;
    pub(super) mod run_toolbar_state;
}

pub(crate) use enums::config_fault::ConfigFault;
pub(crate) use enums::editing_target::EditingTarget;
use implementations::config_book::project_id;
use implementations::config_editor::{
    format_command_for_input, resolve_edited_command, resolve_edited_env_value,
};
pub(crate) use implementations::config_editor::{load_editor_snapshot, write_configs};
use implementations::config_form::PROJECT_ROOT;
pub(crate) use implementations::run_toolbar_state::{
    changes_configs, filter_configs, split_by_source,
};
pub(crate) use structs::config_book::ConfigBook;
pub(crate) use structs::config_form::ConfigForm;
pub(crate) use structs::config_write::ConfigWrite;
pub(crate) use structs::configs_written::ConfigsWritten;
pub(crate) use structs::editor_snapshot::EditorSnapshot;
pub(crate) use structs::env_field::EnvField;
pub(crate) use structs::moved_config::MovedConfig;
pub(crate) use structs::run_toolbar_state::RunToolbarState;
