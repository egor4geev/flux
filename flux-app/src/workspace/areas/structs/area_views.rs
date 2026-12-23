use std::cell::Cell;
use std::rc::Rc;

use crate::workspace::areas::{AreaStrip, TabArea};

/// What the areas keep from frame to frame besides the tabs: a strip each, how much room they have
/// and the border being dragged.
pub(in crate::workspace) struct AreaViews {
    pub(in crate::workspace::areas) strips: [AreaStrip; 3],
    /// The width of the areas together as last laid out; zero before the first frame.
    pub(in crate::workspace::areas) width: Rc<Cell<f32>>,
    /// The side area whose border is dragged.
    pub(in crate::workspace::areas) resizing: Option<TabArea>,
}
