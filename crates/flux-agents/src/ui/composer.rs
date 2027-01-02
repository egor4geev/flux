//! The message field of a Claude chat: what the user writes and sends (↵), and how the session
//! runs — the model, effort, the permission mode, how full the context is.
//!
//! - The field ([`PromptInput`](flux_base::prompt_input::PromptInput)) wraps and grows; ⇧↵ starts a new line. While Claude works a
//!   message waits for the turn to end (the CLI queues it); ⌘↵ sends it at once, stopping the
//!   turn. Esc stops a running turn.
//! - Chips above the text: the editor's file and selected lines (sent as an `@path#L12-20`
//!   mention unless removed), pictures pasted (⌘V) or dropped on the field. Files copied in Finder
//!   or Explorer paste as dropped ones do: pictures attached, the rest mentioned (0.4.1).
//! - `@` lists the project's files (fuzzy, as ⌘P), `/` at the start the session's slash commands;
//!   the list opens above the field, ↑ ↓ ↵ ⇥ Esc drive it.
//! - The card's bottom row (0.10.0): what to attach, the agent before the chat starts, the model with
//!   its effort, the permission mode (⇧⇥ cycles Ask before edits → Accept edits → Plan mode → Auto
//!   mode where the model has it, as in the CLI; Bypass permissions only from the menu, confirmed
//!   there), the context ring, Send / Stop. In a narrow column the words go first
//!   ([`FooterFit`](crate::model::composer::FooterFit)).
//! - Messages waiting for the turn to end are rows above the card: to change, to take back, to send
//!   at once (⌘↵ in the empty field sends the first). One taken back returns only when the agent
//!   lets it go.
//! - While the agent waits for an answer, a message is the answer; Esc in the empty field declines a
//!   permission, ⌘↵ takes the recommended answer.
//! - `!` typed first in the empty field: shell mode (part 10.2) — a green `!` badge, ↵ runs the
//!   command in the project's root ([`AgentSession::run_shell`](crate::session::AgentSession::run_shell)), its output goes to Claude; ⌫ in
//!   the empty field or Esc leaves the mode.
//! - What is typed is kept: it is there when the chat is opened again and after a restart; a new
//!   chat takes up the text another one left (`drafts`).
//! - A subagent's view has a field of its own ([`AgentTarget`]): the CLI can't take a message for a
//!   subagent (a `parent_tool_use_id` on the host's message is ignored — `PROTOCOL.md` §10.1), so
//!   the message goes to Claude, asking it to pass it on with SendMessage — that reaches a running
//!   background agent and resumes a finished one. While a foreground agent runs, Claude waits for
//!   it: the message waits too. No `!`, no ⌘↵ and no Stop there — they would stop Claude's turn and
//!   the agent with it; Esc goes back to the session.
//! - Part «Флаг страны»: while the country check blocks Claude ([`flux_base::region_guard`]) a banner on
//!   top of the card says why, with "Check Again"; Send is off and ↵ keeps the text in the field.
//!   A message that waits for the check's answer shows "Checking the country…" by Send; one the
//!   check sends back comes back into the field as it was written ([`Composer::put_back`]).

/// Enums, one per file.
mod enums {
    pub(super) mod menu_pick;
    pub(super) mod menu_row;
    pub(super) mod picker;
}
/// Structs, one per file.
mod structs {
    pub(super) mod chips;
    pub(super) mod choice_look;
    pub(super) mod draft_keeper;
    pub(super) mod menu_entry;
    pub(super) mod message_composer;
    pub(super) mod open_menu;
    pub(super) mod picker_menu;
    pub(super) mod taken;
}
/// Methods, trait implementations and free functions.
mod implementations {
    mod banners;
    pub(super) mod bindings;
    mod board_annotations;
    mod chips;
    mod chips_row;
    pub(super) mod controls;
    mod drafts;
    mod footer;
    pub(super) mod images;
    pub(super) mod layout;
    mod menu_entry;
    mod message_composer;
    mod open_menu;
    mod own_commands;
    mod picker_menu;
    mod prompt_intelligence;
    pub(super) mod pickers;
    mod queue;
    mod replies;
    mod send_button;
    mod suggestions;
}

pub(crate) use crate::actions::ChooseAgent;
#[cfg(doc)]
use crate::model::composer::AgentTarget;
use enums::menu_pick::MenuPick;
use enums::menu_row::MenuRow;
use enums::picker::Picker;
use implementations::bindings::CONTEXT;
pub(crate) use implementations::bindings::CycleMode;
pub(crate) use implementations::bindings::Send;
pub(crate) use implementations::bindings::SendNow;
pub(crate) use implementations::bindings::Stop;
pub use implementations::bindings::init;
use implementations::controls::context_ring;
use implementations::controls::pulse_dot;
use implementations::images::preview_images;
use implementations::layout::card_ring;
use implementations::layout::place_menu;
use implementations::pickers::mode_icon;
use structs::chips::Chips;
use structs::choice_look::ChoiceLook;
use structs::draft_keeper::DraftKeeper;
use structs::menu_entry::MenuEntry;
pub use structs::message_composer::Composer;
pub(crate) use structs::message_composer::{
    AnnotationsSentCallback, RemoveAnnotationCallback, ShowBoardCallback,
};
use structs::open_menu::OpenMenu;
use structs::picker_menu::PickerMenu;
use structs::taken::Taken;
