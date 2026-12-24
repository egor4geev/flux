use crate::workspace::areas::{DropZone, TabArea};

/// Where a tab (or a file of the tree) being dragged would land.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::workspace) struct TabDrop {
    /// What the pointer is over.
    pub(in crate::workspace) zone: DropZone,
    /// The area it would join, or make.
    pub(in crate::workspace) area: TabArea,
    /// The insertion point in the strip under the pointer; none over the content of an area.
    pub(in crate::workspace) place: Option<usize>,
    /// The place in the window's list it would take, counted before it leaves its own.
    pub(in crate::workspace) to: usize,
}
