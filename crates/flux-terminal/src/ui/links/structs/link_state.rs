use flux_term::GridPoint;

use crate::ui::links::HoveredLink;

/// The links of one terminal: what is under the mouse while ⌘ is held (in a hosted one always).
#[derive(Debug, Default)]
pub struct LinkState {
    /// The element underlines it and the pointer becomes a hand.
    pub(crate) hovered: Option<HoveredLink>,
    /// The cell last looked at: the mouse moves by pixels, and a look may go to the disk. New output
    /// forgets it.
    pub(crate) looked_at: Option<GridPoint>,
}
