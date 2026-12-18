use gpui::{Pixels, Point};

/// A drag that moves a large picture: where it started and the scroll it had then.
pub(in crate::media::ui::image_view) struct Pan {
    pub(in crate::media::ui::image_view) start: Point<Pixels>,
    pub(in crate::media::ui::image_view) offset: Point<Pixels>,
}
