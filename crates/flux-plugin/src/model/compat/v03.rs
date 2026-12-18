//! Plugins built for the API 0.3 and 0.4 (`wit/v0.3`; 0.4 changed only the manifest): Flux runs
//! them with the code of the current version (0.6), as [`super`] does for 0.2.
//!
//! - Every interface but `ui`, `picker` and `claude` is answered by the current implementations
//!   under the 0.3 names: 0.5 only added functions to `dialogs` (`pick-files`) and `process`
//!   (`helper`), 0.6 to `git` (the quiet new branch and checkout), and a 0.3 plugin simply
//!   doesn't import what was added. `claude.new-session` returns the session's id since 0.6: its
//!   0.3 implementation drops it.
//! - `ui` has a 0.3 implementation that converts and goes on to the current one: a tree row and a
//!   tree grew (an avatar, a badge's tone, icons after the label, two lines), and so did the
//!   elements (a picture, an avatar, a QR code, a conversation) and a button (a count). So does
//!   `picker`: its item grew an avatar.
//! - The exports are called through the 0.3 bindings: an event or a window's input 0.3 doesn't
//!   know (a tab closed, a service's message, Claude's tool call, a conversation's input, 0.6's
//!   sessions and tasks) isn't delivered — such a plugin can't have asked for it.

/// The code, by purpose: the bindings, the linker, the interfaces converted, the exports.
mod implementations {
    pub(super) mod converted_interfaces;
    pub(super) mod exports;
    pub(super) mod linking;
    pub(super) mod wit_bindings;
}

pub(crate) use implementations::exports::command_context;
pub(crate) use implementations::exports::event;
pub(crate) use implementations::linking::API;
pub(crate) use implementations::linking::add_to_linker;

pub(crate) use implementations::wit_bindings::bindings;
