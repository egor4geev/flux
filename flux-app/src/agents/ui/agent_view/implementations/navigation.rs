use gpui::{App, KeyBinding, actions};

/// The key context of the chat while a subagent is in sight.
pub const CONTEXT: &str = "ClaudeAgentView";

actions!(
    claude_agent_view,
    [
        /// Esc in a subagent's view: one level up.
        Back,
        /// The newest subagent of the conversation in sight, on the chat's place (what «Watch»
        /// on its card does; UI scenarios can't click).
        OpenLatest,
    ]
);

pub fn init(cx: &mut App) {
    crate::base::keymap::bind_keys(cx, [KeyBinding::new("escape", Back, Some(CONTEXT))]);
}
