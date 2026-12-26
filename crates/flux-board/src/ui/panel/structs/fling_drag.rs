/// Active horizontal swipe-to-dismiss gesture on the floating thumbnail.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FlingDrag {
    pub start_x: f32,
    pub dx: f32,
    pub active: bool,
}
