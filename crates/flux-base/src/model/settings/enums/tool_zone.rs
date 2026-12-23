/// Where the button of a tool stands: the top or the bottom of a strip, or nowhere (the tool is
/// still in the "…" menu, the command palette and the main menu).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ToolZone {
    LeftTop,
    LeftBottom,
    RightTop,
    RightBottom,
    Hidden,
}
