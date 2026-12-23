use gpui::{Hsla, SharedString};

use crate::base::settings::ToolZone;
use crate::frame::ui::launchpad::Choose;

/// A tool with a button on the strips: Flux's own or a plugin's window, all the same to them.
#[derive(Clone)]
pub struct StripTool {
    /// The stable id ([`TOOLS`](crate::base::settings::TOOLS),
    /// [`plugin_tool_id`](crate::base::settings::plugin_tool_id)).
    pub id: SharedString,
    pub label: SharedString,
    /// The asset path of the icon.
    pub icon: SharedString,
    pub keys: Option<SharedString>,
    /// Where it stands until the user moves it.
    pub zone: ToolZone,
    pub open: bool,
    /// A count in the corner, and its text.
    pub badge: Option<(usize, String)>,
    /// The count is about errors.
    pub alarm: bool,
    /// The dot of the agents' state.
    pub dot: Option<Hsla>,
    /// Opens the tool's window, or closes it.
    pub run: Choose,
}
