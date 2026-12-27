//! Actions and keyboard shortcuts for the chat board (parts 1.3 & 1.6).

use gpui::{App, KeyBinding, actions};

/// Key context active on a chat tab (`AgentChat`).
pub const CHAT_KEY_CONTEXT: &str = "ClaudeChat";

actions!(
    flux_board,
    [
        /// ⌥D: open the board or collapse it back to its resting place (thumbnail or hidden).
        ToggleBoard,
        /// ⇧⌥D: hide the board completely from the screen; restore from the composer button or ⌥D.
        DismissBoard,
        /// Toggle full-tab placement for the board.
        ToggleFullBoard,
        /// Place the board alongside the conversation.
        PlaceSide,
        /// Place the board above the conversation.
        PlaceTop,
        /// Collapse the board to a floating thumbnail in the corner.
        PlaceThumbnail,
        /// ⌥M: toggle board annotation mode to mark a spot on the page snapshot.
        AnnotateBoard,
    ]
);

/// Registers board keyboard bindings through `flux-base`'s cross-platform keymap.
pub fn init(cx: &mut App) {
    let context = Some(CHAT_KEY_CONTEXT);
    flux_base::keymap::bind_keys(
        cx,
        [
            KeyBinding::new("alt-d", ToggleBoard, context),
            KeyBinding::new("alt-shift-d", DismissBoard, context),
            KeyBinding::new("alt-m", AnnotateBoard, context),
        ],
    );
}
