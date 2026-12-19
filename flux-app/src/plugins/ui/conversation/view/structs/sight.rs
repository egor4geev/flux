use gpui::{Bounds, Pixels};

/// Which messages were on screen in the last frame (indices in the feed), as drawn.
#[derive(Default)]
pub(in crate::plugins::ui::conversation::view) struct Sight {
    /// The feed's area.
    pub(in crate::plugins::ui::conversation::view) viewport: Option<Bounds<Pixels>>,
    /// Each drawn message's index and bounds (with the screen around what is seen).
    pub(in crate::plugins::ui::conversation::view) drawn: Vec<(usize, Bounds<Pixels>)>,
    /// The frame was drawn in the active window: the user may be looking.
    pub(in crate::plugins::ui::conversation::view) active: bool,
}
