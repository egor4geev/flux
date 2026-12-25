use crate::workspace::areas::TabArea;

/// The part of an area a dragged tab is over.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::workspace) enum DropZone {
    /// The strip: the tab lands between its tabs.
    Strip(TabArea),
    /// The content: at an edge the tab makes a new area there, elsewhere it joins this one.
    Content(TabArea),
}
