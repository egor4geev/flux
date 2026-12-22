use crate::welcome::ui::guide::{Point, Size};

#[repr(C)]
#[derive(Clone, Copy)]
pub(in crate::welcome::ui::guide) struct Rect {
    pub(in crate::welcome::ui::guide) origin: Point,
    pub(in crate::welcome::ui::guide) size: Size,
}
