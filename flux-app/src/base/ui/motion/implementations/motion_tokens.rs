//! The pressed style of a button.

use gpui::Styled;

use crate::base::model::motion::PRESS_SCALE;

/// The press of an icon button, a chip, a primary button: shrinks while held, springs back when let
/// go — for an element's `active` style (`.active(motion::press)`; with `.hover`, set it once).
pub fn press(style: gpui::StyleRefinement) -> gpui::StyleRefinement {
    style.transform_scale(PRESS_SCALE)
}
