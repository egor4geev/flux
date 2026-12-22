use gpui::Hsla;

use crate::base::settings::UiStyle;
use crate::base::theme::UiColors;

/// How the islands look this frame (part 10.4): Islands with gaps on the glass, or Flat panels
/// edge to edge, divided by lines.
#[derive(Clone, Copy)]
pub(in crate::workspace) struct IslandLook {
    pub(in crate::workspace) ui: UiColors,
    pub(in crate::workspace) style: UiStyle,
    pub(in crate::workspace) flat: bool,
    pub(in crate::workspace) gap: f32,
    /// The lines between Flat panels.
    pub(in crate::workspace) line: Hsla,
    /// The islands' borders, across their size.
    pub(in crate::workspace) border: f32,
}
