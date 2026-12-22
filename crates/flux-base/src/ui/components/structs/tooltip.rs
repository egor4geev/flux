use gpui::SharedString;

pub(in crate::ui::components) struct Tooltip {
    pub(in crate::ui::components) text: SharedString,
    pub(in crate::ui::components) keys: Option<SharedString>,
    /// Shown at once after another tooltip (moving along a toolbar): it only fades in.
    pub(in crate::ui::components) handoff: bool,
}
