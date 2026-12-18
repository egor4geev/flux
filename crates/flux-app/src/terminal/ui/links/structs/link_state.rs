use crate::terminal::ui::links::HoveredLink;

/// The links of one terminal: what is under the mouse while ⌘ is held.
#[derive(Debug, Default)]
pub struct LinkState {
    /// The element underlines it and the pointer becomes a hand.
    pub(crate) hovered: Option<HoveredLink>,
}
