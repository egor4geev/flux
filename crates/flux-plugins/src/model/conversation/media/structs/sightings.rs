use std::cell::{Cell, RefCell};
use std::collections::HashMap;

use crate::model::conversation::media::Want;

/// What the media elements of a frame recorded: shared with their prepaint.
#[derive(Default)]
pub(crate) struct Sightings {
    /// The frame being drawn.
    pub(crate) frame: Cell<u64>,
    /// The order the elements were drawn in: the first ones play when not all may.
    pub(crate) next: Cell<u64>,
    /// The elements drawn and what they asked for, by key (this frame's).
    pub(crate) wants: RefCell<HashMap<String, (u64, Want)>>,
    /// Each key's last record: the frame, on screen.
    pub(in crate::model::conversation::media) seen: RefCell<HashMap<String, (u64, bool)>>,
}
