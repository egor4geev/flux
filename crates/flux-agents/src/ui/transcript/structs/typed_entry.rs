use std::rc::Rc;

use flux_base::markdown::Block;

use crate::model::transcript::{TypedPoint, TypedText};

/// An answer typed out in a transcript, or typed there a moment ago.
pub(in crate::ui::transcript) struct TypedEntry {
    pub(in crate::ui::transcript) text: TypedText,
    /// The whole answer as parsed ([`Parsed::blocks`](crate::ui::transcript::Parsed)).
    pub(in crate::ui::transcript) blocks: Rc<Vec<Block>>,
    /// The blocks in sight, up to `shown_to`.
    pub(in crate::ui::transcript) shown: Vec<Block>,
    pub(in crate::ui::transcript) shown_to: TypedPoint,
    /// What it has when it is parsed next shows at once: it came while the chat was out of sight,
    /// or nothing more will.
    pub(in crate::ui::transcript) skip: bool,
    /// The agent is still writing it.
    pub(in crate::ui::transcript) streaming: bool,
    /// Its turn was stopped or failed: there is no more of it to come, though it isn't complete.
    pub(in crate::ui::transcript) cut_short: bool,
    /// Nothing follows it but the end of its turn: it can be typed again.
    pub(in crate::ui::transcript) last: bool,
}
