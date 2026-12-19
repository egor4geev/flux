use gpui::{Entity, SharedString};

use crate::git::log::GitLogView;

/// A tab of the Git window being dragged: also the label next to the pointer.
#[derive(Clone)]
pub struct DraggedLogTab {
    pub view: Entity<GitLogView>,
    pub title: SharedString,
}
