use gpui::{Pixels, Point};

/// A drag that moves a large picture: where it started and the scroll it had then.
pub struct Pan {
    pub start: Point<Pixels>,
    pub offset: Point<Pixels>,
}
