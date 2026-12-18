//! A made-up hub for scenarios (`FLUX_HUB_FAKE=1`): sessions, events and replies without Claude, so
//! the plugin side of API 0.6 can be tried before the real hub ([`crate::agents::hub`]) has them.
//!
//! Three sessions in two projects; every call gets a canned reply. The first `watch` starts a
//! short story in the first session — it works, reads files, writes a message (the text grows),
//! asks to run a command and waits; an `answer` resolves the request and ends the turn with two
//! files changed. A message (`send`) or a new session with a prompt plays a shorter turn. The
//! story runs on a thread of its own that ends with it: nothing ticks while nothing happens.
//! `FLUX_HUB_FAKE_ACTION=<id>` plays the plugin's pult action at the second session after the
//! first watch; `FLUX_HUB_FAKE_PROJECTS` names the two projects (paths split by `:`).

/// Structs, one per file.
mod structs {
    pub(super) mod fake;
}
/// Methods, trait implementations and free functions.
mod implementations {
    pub(super) mod simulation;
}

pub(crate) use implementations::simulation::enabled;
pub(crate) use implementations::simulation::handle;
pub(crate) use implementations::simulation::handle_agents;
use structs::fake::Fake;
