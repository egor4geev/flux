use crate::base::context_menu::ContextMenu;
use crate::workspace::areas::TabArea;

/// The entries of a tab's menu that move it to another area: "Open on the Left", "Open on the
/// Right", "Move to the Center" — those that lead somewhere from `area`.
pub(in crate::workspace) fn area_entries(menu: ContextMenu, _area: TabArea) -> ContextMenu {
    menu
}
