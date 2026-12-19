use gpui::{App, KeyBinding, actions};

actions!(
    claude_composer,
    [
        /// ↵: sends the message (while Claude works it waits for the turn to end).
        Send,
        /// ⌘↵: sends the message now, stopping a running turn.
        SendNow,
        /// Esc: stops the running turn.
        Stop,
        /// ⇧⇥: Ask before edits → Accept edits → Plan mode, as in the CLI.
        CycleMode,
    ]
);

pub(in crate::agents::ui::composer) const CONTEXT: &str = "ClaudeComposer";

pub fn init(cx: &mut App) {
    let context = Some(CONTEXT);
    crate::base::keymap::bind_keys(
        cx,
        [
            KeyBinding::new("enter", Send, context),
            KeyBinding::new("cmd-enter", SendNow, context),
            KeyBinding::new("escape", Stop, context),
            KeyBinding::new("shift-tab", CycleMode, context),
        ],
    );
}
