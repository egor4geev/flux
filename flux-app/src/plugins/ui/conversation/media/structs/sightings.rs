use std::cell::{Cell, RefCell};
use std::collections::HashMap;

use crate::plugins::ui::conversation::media::Want;

/// What the media elements of a frame recorded: shared with their prepaint.
#[derive(Default)]
pub(in crate::plugins::ui::conversation::media) struct Sightings {
    /// The frame being drawn.
    pub(in crate::plugins::ui::conversation::media) frame: Cell<u64>,
    /// The order the elements were drawn in: the first ones play when not all may.
    pub(in crate::plugins::ui::conversation::media) next: Cell<u64>,
    /// The elements drawn and what they asked for, by key (this frame's).
    pub(in crate::plugins::ui::conversation::media) wants: RefCell<HashMap<String, (u64, Want)>>,
    /// Each key's last record: the frame, on screen.
    pub(in crate::plugins::ui::conversation::media) seen: RefCell<HashMap<String, (u64, bool)>>,
}
