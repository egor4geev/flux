use std::rc::Rc;

use gpui::{App, SharedString, Window};

pub(crate) type RunActionCallback = Rc<dyn Fn(&mut Window, &mut App)>;
pub(crate) type RunPredicate = Rc<dyn Fn(&App) -> bool>;

/// Callbacks wired by `Workspace` into the title bar Run capsule.
pub(crate) struct RunCapsuleCallbacks {
    pub(crate) is_popover_open: RunPredicate,
    pub(crate) on_toggle_popover: RunActionCallback,
    pub(crate) on_run: RunActionCallback,
    pub(crate) on_stop: RunActionCallback,
    pub(crate) on_restart: RunActionCallback,
    pub(crate) on_open_modal: RunActionCallback,
    pub(crate) on_open_output: RunActionCallback,
    pub(crate) on_debug: RunActionCallback,
    pub(crate) debug_keys: Option<SharedString>,
    /// The pill of the debugging: to the line the program stands at, else to the panel.
    pub(crate) on_show_debug: RunActionCallback,
    pub(crate) on_continue_debug: RunActionCallback,
    pub(crate) continue_keys: Option<SharedString>,
    pub(crate) on_restart_debug: RunActionCallback,
    pub(crate) on_stop_debug: RunActionCallback,
}
