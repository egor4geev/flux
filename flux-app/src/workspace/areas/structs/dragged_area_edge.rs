use crate::workspace::areas::TabArea;

/// The border between a side area and what is next to it, being dragged.
#[derive(Clone, Copy)]
pub(in crate::workspace::areas) struct DraggedAreaEdge(pub(in crate::workspace::areas) TabArea);
