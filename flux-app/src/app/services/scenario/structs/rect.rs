use crate::app::services::scenario::Point;

#[repr(C)]
#[derive(Clone, Copy)]
pub(in crate::app::services::scenario) struct Rect {
    pub(in crate::app::services::scenario) origin: Point,
    pub(in crate::app::services::scenario) size: Point,
}
