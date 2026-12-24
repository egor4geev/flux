use crate::base::settings::{PanelsSettings, ToolZone};
use crate::frame::ui::launchpad::PlacedTool;

/// The tools and how they stand now, for the scheme of the window.
pub(in crate::frame::ui::settings_look) struct Desk {
    pub panels: PanelsSettings,
    pub tools: Vec<PlacedTool>,
    /// The tools with their default places.
    pub known: Vec<(String, ToolZone)>,
}
