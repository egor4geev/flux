use crate::StretchTarget;

/// Active bottom-left corner stretch of the floating thumbnail.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StretchDrag {
    pub offset_x: f32,
    pub offset_y: f32,
    pub card_width: f32,
    pub card_height: f32,
    pub target: StretchTarget,
}
