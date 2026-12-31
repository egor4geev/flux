//! Running the project's programs and tests: the capsule in the title bar with the configurations
//! and their editor (`.flux/run.toml`), the marks ▶ in the code, and the run panel with the runs,
//! which owns their processes.

pub(crate) mod actions;
pub(crate) mod api;
mod model {
    pub(crate) mod for_agents;
    pub(crate) mod launching;
    pub(crate) mod tabs;
    pub(crate) mod toolbar;
}
mod ui {
    pub(crate) mod marks;
    pub(crate) mod panel;
    pub(crate) mod toolbar;
}

pub(crate) use actions::{
    OpenConfigModal, OpenConfigPopover, ReloadConfigs, RestartActive, RunActive, StopActive,
};
pub(crate) use model::for_agents;
pub(crate) use model::launching::explain;
pub(crate) use model::tabs::RunTab;
pub(crate) use model::toolbar::{MovedConfig, RunToolbarState, changes_configs};
pub(crate) use ui::marks::RunMarks;
pub(crate) use ui::panel::RunPanel;
pub(crate) use ui::toolbar::{
    CapsuleDebug, DebuggedHere, RunActionCallback, RunCapsuleCallbacks, RunConfigModal,
    RunConfigModalEvent, RunPopover, RunPopoverEvent, capsule_anchor, render_run_capsule,
};
