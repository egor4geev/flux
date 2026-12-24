use crate::app::appkit::{Point, Size};

#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct Rect {
    pub(crate) origin: Point,
    pub(crate) size: Size,
}
