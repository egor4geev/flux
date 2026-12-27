//! Keyboard actions and bindings for the standalone board view (3.3).

use gpui::{App, KeyBinding, actions};

actions!(
    board_standalone,
    [
        Back,
        PrevBoard,
        NextBoard,
        FirstBoard,
        LastBoard,
        RequestRefresh,
        ToggleBar,
        MenuUp,
        MenuDown,
        MenuConfirm,
    ]
);

/// Registers standalone board keyboard shortcuts in the global keymap.
pub fn init(cx: &mut App) {
    let ctx = Some("BoardStandalone");
    flux_base::keymap::bind_keys(
        cx,
        [
            KeyBinding::new("escape", Back, ctx),
            KeyBinding::new("left", PrevBoard, ctx),
            KeyBinding::new("right", NextBoard, ctx),
            KeyBinding::new("[", PrevBoard, ctx),
            KeyBinding::new("]", NextBoard, ctx),
            KeyBinding::new("home", FirstBoard, ctx),
            KeyBinding::new("end", LastBoard, ctx),
            KeyBinding::new("cmd-r", RequestRefresh, ctx),
            KeyBinding::new("up", MenuUp, ctx),
            KeyBinding::new("down", MenuDown, ctx),
            KeyBinding::new("enter", MenuConfirm, ctx),
        ],
    );
}
