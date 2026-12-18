use std::time::Instant;

/// A count as last drawn, and when it last grew.
#[derive(Clone, Copy, Debug, Default)]
pub struct Bump {
    /// `None` before the first frame: it takes the count as it is, without a bump.
    pub(in crate::base::model::badge) seen: Option<usize>,
    pub(in crate::base::model::badge) since: Option<Instant>,
}
