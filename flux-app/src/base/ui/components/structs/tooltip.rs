use gpui::SharedString;

pub(in crate::base::ui::components) struct Tooltip {
    pub(in crate::base::ui::components) text: SharedString,
    pub(in crate::base::ui::components) keys: Option<SharedString>,
    /// Shown at once after another tooltip (moving along a toolbar): it only fades in.
    pub(in crate::base::ui::components) handoff: bool,
}
