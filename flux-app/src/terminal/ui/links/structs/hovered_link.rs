use flux_term::GridPoint;

use crate::terminal::api::TerminalLink;

/// The link under the mouse while ⌘ is held: the element underlines its cells (inclusive), a click
/// opens it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HoveredLink {
    pub start: GridPoint,
    pub end: GridPoint,
    pub link: TerminalLink,
}
