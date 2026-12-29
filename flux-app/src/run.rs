//! Run domain in `flux-app`: title bar run capsule, config selector popover, and `.flux/run.toml`
//! editor modal (`0.12.0-beta.1`).

pub(crate) mod actions;
mod model {
    pub(crate) mod toolbar;
}
mod ui {
    pub(crate) mod toolbar;
}

pub(crate) use actions::{
    OpenConfigModal, OpenConfigPopover, ReloadConfigs, RestartActive, RunActive, StopActive,
};
pub(crate) use model::toolbar::RunToolbarState;
pub(crate) use ui::toolbar::{
    RunCapsuleCallbacks, RunConfigModal, RunConfigModalEvent, RunPopover, RunPopoverEvent,
    capsule_anchor, render_run_capsule,
};
