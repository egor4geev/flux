/// Where a dragged tab would land, as the tab drawn next to it sees it: the tabs part before it,
/// or after it (the last tab, for the end of the strip).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Room {
    None,
    Before,
    After,
}
