use gpui::EntityId;

use crate::plugins::ToolKey;
use crate::project::api::AreaWidths;
use crate::workspace::{RightTool, TabArea};

/// The tabs (by item), the active one and the islands: a change of any of them is a change of the
/// project's saved state.
#[derive(Clone, PartialEq)]
pub(in crate::workspace) struct LayoutKey {
    pub(in crate::workspace) tabs: Vec<(EntityId, TabArea)>,
    pub(in crate::workspace) pinned: Vec<bool>,
    pub(in crate::workspace) active: usize,
    /// The tabs in sight in the areas, and how wide the side ones are.
    pub(in crate::workspace) shown: [Option<EntityId>; 3],
    pub(in crate::workspace) widths: AreaWidths,
    pub(in crate::workspace) islands: [bool; 6],
    pub(in crate::workspace) left: Option<ToolKey>,
    pub(in crate::workspace) right: Option<RightTool>,
}
