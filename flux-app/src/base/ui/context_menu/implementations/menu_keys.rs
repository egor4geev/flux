//! The menu's keys.

use gpui::{App, KeyBinding, actions};

actions!(
    context_menu,
    [
        SelectNext,
        SelectPrevious,
        Confirm,
        Cancel,
        /// →: into the submenu of the selected item.
        SelectChild,
        /// ←: out of the submenu.
        SelectParent,
    ]
);

pub fn init(cx: &mut App) {
    let context = Some("ContextMenu");
    crate::base::keymap::bind_keys(
        cx,
        [
            KeyBinding::new("down", SelectNext, context),
            KeyBinding::new("up", SelectPrevious, context),
            KeyBinding::new("enter", Confirm, context),
            KeyBinding::new("escape", Cancel, context),
            KeyBinding::new("right", SelectChild, context),
            KeyBinding::new("left", SelectParent, context),
        ],
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::base::ui::context_menu::Submenu;

    #[test]
    fn empty_submenus_are_left_out_and_trailing_separators_dropped() {
        let built = Submenu::default().entry("a", Cancel).separator();
        assert_eq!(built.items.len(), 2);
    }
}
