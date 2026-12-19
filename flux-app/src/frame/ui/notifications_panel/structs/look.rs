/// How a row is drawn.
#[derive(Clone, Copy)]
pub(in crate::frame::ui::notifications_panel) struct Look {
    pub(in crate::frame::ui::notifications_panel) selected: bool,
    /// Highlighted as new.
    pub(in crate::frame::ui::notifications_panel) fresh: bool,
}
