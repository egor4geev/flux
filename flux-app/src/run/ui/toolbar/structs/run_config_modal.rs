use std::path::PathBuf;
use std::rc::Rc;

use flux_run::{RunConfig, RunKind, RunLanguage};
use gpui::{Entity, FocusHandle, ScrollHandle, SharedString, Subscription};

use crate::base::components::Segments;
use crate::base::input::TextInput;
use crate::run::model::toolbar::EditingTarget;
use crate::run::ui::toolbar::structs::env_row_inputs::EnvRowInputs;

/// Sheet modal for creating, editing, previewing, and deleting `.flux/run.toml` configurations.
pub(crate) struct RunConfigModal {
    pub(in crate::run::ui::toolbar) project_root: PathBuf,
    pub(in crate::run::ui::toolbar) baseline_raw: Option<String>,
    pub(in crate::run::ui::toolbar) saved_project: Vec<RunConfig>,
    pub(in crate::run::ui::toolbar) auto_configs: Vec<RunConfig>,
    pub(in crate::run::ui::toolbar) editing: EditingTarget,
    pub(in crate::run::ui::toolbar) blocked: bool,
    pub(in crate::run::ui::toolbar) editing_kind: RunKind,
    pub(in crate::run::ui::toolbar) editing_language: RunLanguage,
    pub(in crate::run::ui::toolbar) orig_cmd_input: String,
    pub(in crate::run::ui::toolbar) orig_command: String,
    pub(in crate::run::ui::toolbar) orig_args: Vec<String>,
    pub(in crate::run::ui::toolbar) name_input: Entity<TextInput>,
    pub(in crate::run::ui::toolbar) command_input: Entity<TextInput>,
    pub(in crate::run::ui::toolbar) cwd_input: Entity<TextInput>,
    pub(in crate::run::ui::toolbar) pre_launch_input: Entity<TextInput>,
    pub(in crate::run::ui::toolbar) env_rows: Vec<EnvRowInputs>,
    pub(in crate::run::ui::toolbar) kind_segments: Rc<Segments>,
    pub(in crate::run::ui::toolbar) error_message: Option<SharedString>,
    pub(in crate::run::ui::toolbar) sidebar_scroll: ScrollHandle,
    pub(in crate::run::ui::toolbar) form_scroll: ScrollHandle,
    pub(in crate::run::ui::toolbar) focus_handle: FocusHandle,
    pub(in crate::run::ui::toolbar) _subscriptions: Vec<Subscription>,
}
