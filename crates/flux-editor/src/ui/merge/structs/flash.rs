use std::ops::Range;
use std::time::Instant;

use crate::model::merge::Block;

/// A block just decided — a side taken or left out, the magic wand: its colors glide from how they
/// were to how they are now ([`motion::FADE`]) instead of flipping at once, and the lines it brought
/// into the result are tinted a moment, then the tint fades. The next edit of the result ends it.
///
/// [`motion::FADE`]: flux_base::motion::FADE
pub(in crate::ui::merge) struct Flash {
    pub(in crate::ui::merge) block: usize,
    /// The block before the decision.
    pub(in crate::ui::merge) was: Block,
    /// The lines brought into the result (empty when a side was left out).
    pub(in crate::ui::merge) lines: Range<u32>,
    pub(in crate::ui::merge) since: Instant,
}
