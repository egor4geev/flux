use std::cell::Cell;
use std::rc::Rc;

use crate::plugins::ui::suggestions::Content;

/// What a slot draws in a frame.
pub(in crate::plugins::ui::suggestions) struct Frame {
    pub(in crate::plugins::ui::suggestions) content: Content,
    /// Gone: drawn without input, fading out — how far its exit has come (0 → 1).
    pub(in crate::plugins::ui::suggestions) leaving: Option<f32>,
    /// Sliding: how much of the room shows; `None` — at rest, laid out as it is.
    pub(in crate::plugins::ui::suggestions) shown: Option<f32>,
    pub(in crate::plugins::ui::suggestions) height: Rc<Cell<f32>>,
}
