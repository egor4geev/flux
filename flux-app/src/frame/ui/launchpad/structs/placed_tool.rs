use gpui::SharedString;

use crate::base::settings::ToolZone;

/// A tool as Settings place it on the strips: what it is and where it stands by default.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlacedTool {
    /// The stable id, as a [`StripTool`](crate::frame::ui::launchpad::StripTool)'s.
    pub id: SharedString,
    pub label: SharedString,
    /// The asset path of the icon.
    pub icon: SharedString,
    pub zone: ToolZone,
}
