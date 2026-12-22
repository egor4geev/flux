//! Plugins built for the API 0.5 (`wit/v0.5`): Flux runs them with the code of the current
//! version (0.6), as [`super`] does for 0.2 and [`super::v03`] for 0.3.
//!
//! - 0.6 added two interfaces (`claude-remote`, `tasks`) and functions to `git` (the quiet new
//!   branch and checkout), which a 0.5 plugin simply doesn't import: every interface of 0.5 is
//!   answered by the current implementations under the 0.5 names, and the 0.5 bindings take the
//!   current types for them (`with`) — no conversions. Only `claude.new-session` changed its
//!   result (0.6 returns the session's id): its 0.5 implementation drops the id.
//! - Only `events` changed: 0.6 added Claude's sessions, the computer's state, the pult's actions
//!   and the tasks' queries. The exports are called through the 0.5 bindings, and such an event
//!   isn't delivered — a 0.5 plugin can't have asked for it (it can't watch, it can't be a source
//!   of tasks).

/// The code, by purpose: the bindings, the linker, the interfaces converted, the exports.
mod implementations {
    pub(super) mod converted_interfaces;
    pub(super) mod exports;
    pub(super) mod linking;
    pub(super) mod wit_bindings;
}

pub(crate) use implementations::exports::event;
pub(crate) use implementations::linking::API;
pub(crate) use implementations::linking::add_to_linker;

pub(crate) use implementations::wit_bindings::bindings;
