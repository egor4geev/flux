use std::collections::HashMap;
use std::time::Instant;

use crate::welcome::ui::guide::Tour;

/// The live tasks: which are done, and when each picture's show started.
#[derive(Default)]
pub struct Tasks {
    /// Tasks done (the user pressed the keys), with when.
    pub done: HashMap<Tour, Instant>,
    /// When each picture's show starts: by itself a moment after its slide shows (a moment in the
    /// future then), or at once by the task's keys.
    pub played: HashMap<Tour, Instant>,
}
