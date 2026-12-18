use gpui::{Entity, SharedString};

use crate::terminal::TerminalGroup;

/// A terminal tab being dragged: between the panel's tab strip and the editor's. It is also the
/// label next to the pointer.
#[derive(Clone)]
pub struct DraggedTerminal {
    pub group: Entity<TerminalGroup>,
    pub title: SharedString,
}
