use std::collections::HashMap;

use crate::welcome::ui::guide::Tour;

/// The live tasks: how many times the keys of each were pressed.
#[derive(Default)]
pub struct Tasks {
    pub(in crate::welcome::ui::tour) tried: HashMap<Tour, usize>,
}
