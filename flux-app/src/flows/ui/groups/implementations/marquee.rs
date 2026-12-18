use crate::flows::ui::groups::Marquee;
use crate::flows::view::geometry::Rect;

impl Marquee {
    pub(in crate::flows::ui) fn rect(&self) -> Rect {
        Rect {
            min_x: self.start.x.min(self.current.x),
            min_y: self.start.y.min(self.current.y),
            max_x: self.start.x.max(self.current.x),
            max_y: self.start.y.max(self.current.y),
        }
    }
}
