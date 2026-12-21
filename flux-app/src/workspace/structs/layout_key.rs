use gpui::EntityId;

use crate::plugins::ToolKey;
use crate::workspace::RightTool;

/// The tabs (by item), the active one and the islands: a change of any of them is a change of the
/// project's saved state.
#[derive(Clone, PartialEq)]
pub(in crate::workspace) struct LayoutKey {
    pub(in crate::workspace) tabs: Vec<EntityId>,
    pub(in crate::workspace) active: usize,
    pub(in crate::workspace) islands: [bool; 5],
    pub(in crate::workspace) left: Option<ToolKey>,
    pub(in crate::workspace) right: Option<RightTool>,
}
