//! The message field of a Claude chat: what the user writes and sends (↵), and how the session
//! runs — the model, effort, the permission mode, how full the context is.
//!
//! - The field ([`PromptInput`](crate::base::prompt_input::PromptInput)) wraps and grows; ⇧↵ starts a new line. While Claude works a
//!   message waits for the turn to end (the CLI queues it); ⌘↵ sends it at once, stopping the
//!   turn. Esc stops a running turn.
//! - Chips above the text: the editor's file and selected lines (sent as an `@path#L12-20`
//!   mention unless removed), pictures pasted (⌘V) or dropped on the field. Files copied in Finder
//!   or Explorer paste as dropped ones do: pictures attached, the rest mentioned (0.4.1).
//! - `@` lists the project's files (fuzzy, as ⌘P), `/` at the start the session's slash commands;
//!   the list opens above the field, ↑ ↓ ↵ ⇥ Esc drive it.
//! - The card's bottom row: the model, effort and permission mode pickers (⇧⇥ cycles Ask before
//!   edits → Accept edits → Plan mode → Auto mode where the model has it, as in the CLI; Bypass
//!   permissions only from the menu), the context ring, attach, Send / Stop (part 10.2, the chat's
//!   new look).
//! - `!` typed first in the empty field: shell mode (part 10.2) — a green `!` badge, ↵ runs the
//!   command in the project's root ([`ClaudeSession::run_shell`](crate::agents::session::ClaudeSession::run_shell)), its output goes to Claude; ⌫ in
//!   the empty field or Esc leaves the mode.
//! - A subagent's view has a field of its own ([`AgentTarget`]): the CLI can't take a message for a
//!   subagent (a `parent_tool_use_id` on the host's message is ignored — `PROTOCOL.md` §10.1), so
//!   the message goes to Claude, asking it to pass it on with SendMessage — that reaches a running
//!   background agent and resumes a finished one. While a foreground agent runs, Claude waits for
//!   it: the message waits too. No `!`, no ⌘↵ and no Stop there — they would stop Claude's turn and
//!   the agent with it; Esc goes back to the session.
//! - Part «Флаг страны»: while the country check blocks Claude ([`crate::base::region_guard`]) a banner on
//!   top of the card says why, with "Check Again"; Send is off and ↵ keeps the text in the field.
//!   A message that waits for the check's answer shows "Checking the country…" by Send; one the
//!   check sends back comes back into the field as it was written ([`Composer::put_back`]).

/// Enums, one per file.
mod enums {
    pub(super) mod item;
    pub(super) mod picker;
    pub(super) mod token;
}
/// Structs, one per file.
mod structs {
    pub(super) mod agent_target;
    pub(super) mod chips;
    pub(super) mod choice;
    pub(super) mod editing;
    pub(super) mod editor_context;
    pub(super) mod file_search;
    pub(super) mod message_composer;
    pub(super) mod open_menu;
    pub(super) mod returned;
    pub(super) mod sent;
    pub(super) mod suggestions;
}
/// Methods, trait implementations and free functions.
mod implementations {
    mod agent_target;
    pub(super) mod bindings;
    mod chips;
    mod choice;
    pub(super) mod commands;
    pub(super) mod controls;
    mod editor_context;
    mod file_search;
    pub(super) mod images;
    mod item;
    pub(super) mod labels;
    pub(super) mod layout;
    pub(super) mod mentions;
    pub(super) mod message_composer;
    mod open_menu;
    mod returned;
    pub(super) mod session_commands;
    mod token;
}

pub(crate) use crate::agents::actions::{ChooseAgent, ChooseEffort, ChooseMode, ChooseModel};
use enums::item::Item;
use enums::picker::Picker;
use enums::token::Token;
use implementations::bindings::CONTEXT;
pub(crate) use implementations::bindings::CycleMode;
pub(crate) use implementations::bindings::Send;
pub(crate) use implementations::bindings::SendNow;
pub(crate) use implementations::bindings::Stop;
pub use implementations::bindings::init;
use implementations::commands::shell_words;
use implementations::commands::short_tokens;
use implementations::controls::char_byte;
use implementations::controls::context_ring;
pub(crate) use implementations::controls::follow_block;
use implementations::controls::pulse_dot;
use implementations::images::image_format;
use implementations::images::is_sendable;
use implementations::images::preview_images;
use implementations::labels::effort_label;
pub(crate) use implementations::labels::effort_short;
use implementations::labels::find_model;
use implementations::labels::menu_modes;
use implementations::labels::mode_color;
use implementations::labels::mode_label;
use implementations::labels::mode_role;
pub(crate) use implementations::labels::mode_role_label;
pub(crate) use implementations::labels::model_label;
use implementations::labels::next_mode;
use implementations::layout::card_ring;
use implementations::layout::place_menu;
use implementations::mentions::mention_path;
use implementations::mentions::token_at;
use implementations::message_composer::RENAME;
use implementations::message_composer::RESUME;
use implementations::session_commands::is_resume;
use implementations::session_commands::parse_rename;
pub use structs::agent_target::AgentTarget;
use structs::chips::Chips;
use structs::choice::Choice;
use structs::editing::Editing;
pub use structs::editor_context::EditorContext;
use structs::file_search::FileSearch;
pub use structs::message_composer::Composer;
use structs::open_menu::OpenMenu;
pub use structs::returned::Returned;
use structs::sent::Sent;
use structs::suggestions::Suggestions;
