use std::time::Instant;

use crate::model::transcript::TypedPoint;

/// The typing of one answer: what of it is in sight and when the next letter comes. The answer
/// itself is whole in the session from the start — this is only how it shows.
#[derive(Debug, Clone, Default)]
pub(crate) struct TypedText {
    pub(in crate::model::transcript) point: TypedPoint,
    /// When it last moved on; `None` while it rests: paused, or everything received is shown.
    pub(in crate::model::transcript) clock: Option<Instant>,
    /// Milliseconds of the normal pace left until the next letter.
    pub(in crate::model::transcript) due: f32,
    pub(in crate::model::transcript) paused: bool,
    /// The user asked for the whole answer: what is still to come shows as it comes.
    pub(in crate::model::transcript) whole: bool,
    /// A finished answer typed again at its exact pace: nothing hurries it.
    pub(in crate::model::transcript) replay: bool,
}
