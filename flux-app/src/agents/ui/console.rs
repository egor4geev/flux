//! The Claude console (part «Пульт Claude», wiki Roadmap): the left island's tool window in place
//! of the project tree, as the commit window. It lists the project's sessions — "Now" (live ones
//! and unloaded ones not archived: a status dot, the title, one phrase of what happens), then the
//! history in three groups that fold: "Recent" (the last 12 hours), "This Week" (older, within 7
//! days), "All" (every session of this folder; archived ones behind "Show archived") — and the
//! subscription limits at the
//! bottom. A session's chat lives only in the editor's tabs; closing its tab doesn't end the session
//! ([`crate::agents::ClaudeStore::console`]).
//!
//! A waiting session's question stays open under it (digits answer it too); a plan's approval,
//! a done session's Review and Rollback show on the row under the mouse or selected. ⌘Esc focuses
//! the console; a click shows the session's tab and keeps the keyboard here, ↵ and a double click
//! go into its chat; F2 renames, ⌘⌫ closes (out of "Now", into the history), the menu archives
//! (out of the history too), ⇧F10 opens the menu, ⌘F filters "All". While `claude` isn't ready, the console says what to do about it: install (the command
//! typed into a terminal), sign in, try again.
//!
//! The country check (part «Флаг страны», [`crate::base::region_guard`]): the flag next to the title, and
//! while Claude is blocked a banner over the list says why, with Check Again; asked again after a
//! block, it says Flux is checking.

/// Enums, one per file.
mod enums {
    pub(super) mod row_id;
    pub(super) mod section;
    pub(super) mod waiting;
}
/// Structs, one per file.
mod structs {
    pub(super) mod claude_console;
    pub(super) mod filter_agent;
    pub(super) mod menu;
    pub(super) mod picks;
    pub(super) mod quick_permission;
    pub(super) mod quick_question;
    pub(super) mod row;
    pub(super) mod row_key;
    pub(super) mod shown;
}
/// Methods, trait implementations and free functions.
mod implementations {
    pub(super) mod bindings;
    pub(super) mod claude_console;
    pub(super) mod indicators;
    mod picks;
    mod quick_question;
    pub(super) mod rows;
    pub(super) mod selection;
    pub(super) mod timestamps;
}

pub(crate) use crate::agents::actions::{AnswerOption, PluginAction};
pub(crate) use crate::agents::api::{ClaudeConsoleEvent, SessionRef};
use enums::row_id::RowId;
use enums::section::Section;
use enums::waiting::Waiting;
pub(crate) use implementations::bindings::ArchiveSelected;
use implementations::bindings::CONTEXT;
pub(crate) use implementations::bindings::CloseSelected;
pub(crate) use implementations::bindings::FocusFilter;
pub(crate) use implementations::bindings::Leave;
pub(crate) use implementations::bindings::NextQuestion;
pub(crate) use implementations::bindings::OpenSelected;
pub(crate) use implementations::bindings::OpenSelectedInTerminal;
pub(crate) use implementations::bindings::RenameSelected;
pub(crate) use implementations::bindings::SelectNext;
pub(crate) use implementations::bindings::SelectPrevious;
pub(crate) use implementations::bindings::ShowMenu;
pub(crate) use implementations::bindings::StopSelected;
pub use implementations::bindings::init;
use implementations::claude_console::MAX_OPTIONS;
use implementations::indicators::hollow_dot;
use implementations::indicators::install_option;
use implementations::indicators::spinner_dot;
use implementations::rows::group_history;
use implementations::rows::matches_filter;
use implementations::rows::row_element_id;
use implementations::rows::row_names;
use implementations::selection::next_selected_for_live_session;
use implementations::selection::session_id;
use implementations::timestamps::resets_at;
use implementations::timestamps::seconds;
use implementations::timestamps::short_when;
use implementations::timestamps::under;
use implementations::timestamps::worked_ago;
pub use structs::claude_console::ClaudeConsole;
use structs::filter_agent::FilterAgent;
use structs::menu::Menu;
use structs::picks::Picks;
use structs::quick_permission::QuickPermission;
use structs::quick_question::QuickQuestion;
use structs::row::Row;
use structs::row_key::RowKey;
use structs::shown::Shown;
