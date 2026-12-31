use std::collections::HashMap;
use std::time::Instant;

use crate::model::console::RowPresses;

/// Keeps a press from what has just come under it: a click or a key meant for what was there a
/// moment before would answer another question, or stop another program.
pub(crate) struct PressGuard<K> {
    /// The rows as last drawn, from the top.
    pub(in crate::model::console) rows: Vec<(K, RowPresses)>,
    /// When what can be pressed in a row last changed.
    pub(in crate::model::console) changed: HashMap<K, Instant>,
    /// When it last changed in any of them: the rows under it moved.
    pub(in crate::model::console) moved: Option<Instant>,
}
