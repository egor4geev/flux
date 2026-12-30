//! Pure state and helpers for the Run toolbar, configuration filtering, safe `.flux/run.toml`
//! persistence, and elapsed timer formatting.

mod enums {
    pub(super) mod editing_target;
}

mod structs {
    pub(super) mod editor_snapshot;
    pub(super) mod run_toolbar_state;
}

mod implementations {
    pub(super) mod config_editor;
    pub(super) mod run_toolbar_state;
}

pub(crate) use enums::editing_target::EditingTarget;
pub(crate) use implementations::config_editor::{
    delete_project_entry, format_command_for_input, load_editor_snapshot, resolve_edited_command,
    resolve_edited_env_value, save_project_entry,
};
pub(crate) use implementations::run_toolbar_state::{
    changes_configs, filter_configs, split_by_source,
};
pub(crate) use structs::run_toolbar_state::RunToolbarState;
