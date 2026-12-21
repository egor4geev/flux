//! The keys of the branches popup.

use gpui::{App, KeyBinding, actions};

actions!(
    branches_popup,
    [
        SelectNext,
        SelectPrevious,
        SelectNextPage,
        SelectPreviousPage,
        Expand,
        Collapse,
        Confirm,
        Dismiss,
        ToggleFavorite,
    ]
);

pub fn init(cx: &mut App) {
    let popup = Some("BranchesPopup");
    crate::base::keymap::bind_keys(
        cx,
        [
            KeyBinding::new("down", SelectNext, popup),
            KeyBinding::new("up", SelectPrevious, popup),
            KeyBinding::new("ctrl-n", SelectNext, popup),
            KeyBinding::new("ctrl-p", SelectPrevious, popup),
            KeyBinding::new("pagedown", SelectNextPage, popup),
            KeyBinding::new("pageup", SelectPreviousPage, popup),
            KeyBinding::new("enter", Confirm, popup),
            KeyBinding::new("escape", Dismiss, popup),
            // Branch names can't contain spaces: Space stars the selected branch (as in JetBrains
            // IDEs); on any other row it types a space.
            KeyBinding::new("space", ToggleFavorite, popup),
            // ←/→ open and close the tree's nodes and a branch's actions, as in JetBrains' popups: the
            // search field gives them up (bound deeper than the field's own keys, and later).
            KeyBinding::new("right", Expand, Some("BranchesPopup > TextInput")),
            KeyBinding::new("left", Collapse, Some("BranchesPopup > TextInput")),
        ],
    );
}
