//! Part 10.2: what the user does with the conversation's messages and turns — copy, edit and send
//! again, rewind the code to before a message, review or roll back a turn's changes (the "Done"
//! card) or one edit, stop a `!` command, open a subagent's conversation, preview a picture. The
//! transcript draws the buttons; the work is here.
//!
//! Rolling back is Flux's own: the model knows every edit of Claude with its file's text before it
//! (the result's `originalFile`) and works out the text after it ([`FileRestore`](flux_agent::FileRestore)); a file that
//! differs from that on disk changed since, and the question says so. Claude's edits only — what
//! its commands changed stays. The CLI has `rewind_files` too, but only for sessions that ran with
//! file checkpointing on from their start, which Flux's sessions until now didn't.

mod edits;
mod review;
/// UI scenarios can't hover a message or click a card's buttons: the same actions on the last
/// message, turn and edit of the conversation (`action:claude_turns::EditLastMessage`).
#[cfg(feature = "scenario")]
mod scenario;

pub(crate) use edits::{
    changed_since, current, guard_root, restore_files, scenario_actions, to_restore,
};
