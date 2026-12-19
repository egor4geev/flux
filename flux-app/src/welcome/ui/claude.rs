//! Agents setup (the welcome guide's fourth slide, mockups `02` / `02b`): probes every registered
//! coding agent (Google Gemini, Claude Code, …), lets the user sign in or install inside an inline
//! terminal, pick the default agent, and preview how Flux's interface buttons adapt to the chosen
//! agent's name.

/// The structs, one per file.
mod structs {
    pub(super) mod claude_step;
    pub(super) mod inline_terminal;
}
/// The code: the slide's methods and view, the inline terminal's keys, the sign-in dot, the Flux
/// windows the slide refreshes.
mod implementations {
    pub(super) mod busy_dot;
    mod claude_step;
    pub(super) mod flux_windows;
    pub(super) mod terminal_keys;
}

use implementations::busy_dot::busy_dot;
use implementations::flux_windows::check_every_window;
pub(super) use implementations::flux_windows::front_workspace;
use implementations::terminal_keys::bind_keys;
pub use structs::claude_step::ClaudeStep;
use structs::inline_terminal::InlineTerminal;
