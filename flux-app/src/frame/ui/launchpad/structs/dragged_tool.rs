use gpui::SharedString;

/// A tool's button on its way to another place.
#[derive(Clone)]
pub(in crate::frame::ui::launchpad) struct DraggedTool {
    pub id: SharedString,
    pub icon: SharedString,
}
