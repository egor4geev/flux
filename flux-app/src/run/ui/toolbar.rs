//! UI components of the Run domain: title bar capsule, target selector popover, and `.flux/run.toml`
//! configuration editor modal.

mod enums {
    pub(super) mod capsule_debug;
    pub(super) mod run_config_modal_event;
    pub(super) mod run_popover_event;
}

mod structs {
    pub(super) mod config_fields;
    pub(super) mod debugged_here;
    pub(super) mod env_row_inputs;
    pub(super) mod run_capsule_callbacks;
    pub(super) mod run_config_modal;
    pub(super) mod run_popover;
}

mod implementations {
    pub(super) mod capsule;
    mod capsule_debugging;
    mod config_fields;
    pub(super) mod language_icon;
    pub(super) mod run_config_modal;
    mod run_config_modal_render;
    mod run_config_sidebar;
    pub(super) mod run_popover;
}

pub(crate) use enums::capsule_debug::CapsuleDebug;
pub(crate) use enums::run_config_modal_event::RunConfigModalEvent;
pub(crate) use enums::run_popover_event::RunPopoverEvent;
pub(crate) use implementations::capsule::{capsule_anchor, render_run_capsule};
pub(crate) use structs::debugged_here::DebuggedHere;
pub(crate) use structs::run_capsule_callbacks::{RunActionCallback, RunCapsuleCallbacks};
pub(crate) use structs::run_config_modal::RunConfigModal;
pub(crate) use structs::run_popover::RunPopover;
