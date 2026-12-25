use gpui::SharedString;

use crate::api::SessionRef;

/// A level-1 console session being dragged onto a folder or back to root.
#[derive(Clone)]
pub(in crate::ui::console) struct DraggedConsoleSession {
    pub(in crate::ui::console) target: SessionRef,
    pub(in crate::ui::console) title: SharedString,
    pub(in crate::ui::console) agent_id: String,
    pub(in crate::ui::console) source_folder_id: Option<String>,
}
