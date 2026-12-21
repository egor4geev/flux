//! The keys of updating, pulling and fetching.

use gpui::{App, KeyBinding, actions};

actions!(git_sync, [Confirm, Dismiss, SelectNext, SelectPrevious]);

pub fn init(cx: &mut App) {
    let update = Some("UpdateDialog");
    let pull = Some("PullDialog");
    crate::base::keymap::bind_keys(
        cx,
        [
            KeyBinding::new("enter", Confirm, update),
            KeyBinding::new("escape", Dismiss, update),
            KeyBinding::new("down", SelectNext, update),
            KeyBinding::new("up", SelectPrevious, update),
            KeyBinding::new("enter", Confirm, pull),
            KeyBinding::new("cmd-enter", Confirm, pull),
            KeyBinding::new("escape", Dismiss, pull),
            KeyBinding::new("down", SelectNext, pull),
            KeyBinding::new("up", SelectPrevious, pull),
        ],
    );
}
