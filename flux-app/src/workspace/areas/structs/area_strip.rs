use std::rc::Rc;

use gpui::ScrollHandle;

use crate::base::components::Segments;
use crate::base::tab_strip::TabStrip;

/// The strip of one area, kept from frame to frame: its scrolling and its motion (the highlight
/// gliding to the tab in sight, tabs gliding into place, closed ones fading out); under it, the
/// switch between an SVG's text and picture.
pub(in crate::workspace) struct AreaStrip {
    pub(in crate::workspace) scroll: ScrollHandle,
    pub(in crate::workspace) motion: TabStrip,
    pub(in crate::workspace) views: Rc<Segments>,
}
