use gpui::Entity;

use crate::ui::chat::AgentChat;

/// A session's editor tab being dragged along the tabs: also the label next to the pointer.
#[derive(Clone)]
pub struct DraggedAgentChat {
    pub chat: Entity<AgentChat>,
    pub title: gpui::SharedString,
}
