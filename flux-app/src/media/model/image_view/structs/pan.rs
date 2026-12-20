use gpui::{Pixels, Point};

/// A drag that moves a large picture: where it started and the scroll it had then.
pub(in crate::media) struct Pan {
    pub(in crate::media) start: Point<Pixels>,
    pub(in crate::media) offset: Point<Pixels>,
}
