use std::rc::Rc;

use gpui::{App, Window};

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
}
