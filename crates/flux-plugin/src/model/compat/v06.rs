//! Plugins built for the API 0.6 (`wit/v0.6`): Flux runs them with the code of the current
//! version (0.7), as [`super`] does for 0.2, [`super::v03`] for 0.3, and [`super::v05`] for 0.5.
//!
//! - Every interface unchanged between 0.6 and 0.7 is answered directly by the current
//!   implementations under the 0.6 names (`with`) — no conversions.
//! - `claude` delegates to `agent` (opening a session at the default agent).
//! - `claude-remote` delegates to `agent-remote` (dropping 0.7's per-agent fields, context usage,
//!   model, and quota groups).
//! - `tasks` delegates to 0.7's `tasks` (filling `agent: None` in and dropping `agent` out).
//! - `events` converts `Agent*` events back to 0.6's `Claude*` variants and drops `AgentsChanged`.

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

use implementations::converted_interfaces::{
    to_v6_limits, to_v6_query, to_v6_region, to_v6_request, to_v6_session, to_v6_steps,
    to_v6_system_event, to_v6_text, to_v6_turn,
};

pub(crate) use implementations::wit_bindings::bindings;
