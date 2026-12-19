use gpui::Entity;

use crate::agents::ui::chat::ClaudeChat;

/// A session's editor tab being dragged along the tabs: also the label next to the pointer.
#[derive(Clone)]
pub struct DraggedClaudeChat {
    pub chat: Entity<ClaudeChat>,
    pub title: gpui::SharedString,
}
