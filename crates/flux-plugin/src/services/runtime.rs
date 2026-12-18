//! A running plugin. Each instance has its own thread with its wasmtime store: the window posts
//! calls to it ([`Instance::run_command`], [`Instance::send_event`]) and never waits for them; the
//! plugin's calls that need the window come back as [`PluginMessage`]s to the window's channel.
//! A call that needs an answer from the window (the text of a document) blocks the plugin's
//! thread until the window replies — never the other way round, so a plugin can't freeze Flux.
//!
//! A trap (a panic in the plugin), a call longer than [`CALL_LIMIT`] or more memory than
//! [`MEMORY_LIMIT`] stops the instance: [`MessageKind::Stopped`] says why, and the window offers
//! to restart it. The limit is on the plugin's own time: what a call waits for inside the API (a
//! response, a program, the window — `HostState::waited`) is given back by the epoch's callback.
//! Components are compiled by Cranelift once and cached in `paths::cache_dir()`. A component built
//! for an older API (0.2, 0.3 and 0.4, 0.5) is linked and called through its own bindings
//! ([`crate::compat`]); the manifest's `api` must name the version the component imports.
//!
//! The sandbox is WASI 0.2: the project root (as the manifest's `project` permission says), the
//! folders outside the project its `folders` permission lists and the plugin's data folder, each at
//! its real absolute path; stdout and stderr go to the plugin's log. A plugin with access to the
//! project is restarted (`deactivate`, `activate`) when the window's project root changes: its
//! sandbox is opened on the root.
//!
//! The API's background work — a started request, the plugin's server, a started program, a timer
//! — tells the plugin about itself with events posted straight into its queue ([`EventSender`]),
//! not through the window. Waiting inside a call (for a response, a program, the window) doesn't
//! count toward the time limit.

/// The enums, one per file.
mod enums {
    pub(super) mod call;
    pub(super) mod exports;
}
/// The structs, one per file.
mod structs {
    pub(super) mod call_clock;
    pub(super) mod event_sender;
    pub(super) mod instance;
    pub(super) mod runner;
    pub(super) mod runner_config;
    pub(super) mod shared;
    pub(super) mod state;
    pub(super) mod stop;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod call_clock;
    pub(super) mod engine_setup;
    pub(super) mod event_sender;
    pub(super) mod exports;
    pub(super) mod instance;
    pub(super) mod instance_thread;
    pub(super) mod limit_messages;
    pub(super) mod runner;
    pub(super) mod state;
    pub(super) mod stop;
    pub(super) mod store_setup;
}

pub use implementations::engine_setup::CALL_LIMIT;
pub use implementations::engine_setup::MEMORY_LIMIT;
pub(crate) use implementations::engine_setup::call_limit;
pub(crate) use implementations::engine_setup::config;
#[cfg(test)]
pub(crate) use implementations::engine_setup::engine;
#[cfg(test)]
pub(crate) use implementations::engine_setup::test_limits;
pub(crate) use structs::event_sender::EventSender;
pub use structs::instance::Instance;
pub(crate) use structs::state::State;

use enums::call::Call;
use enums::exports::Exports;
use implementations::engine_setup::shared;
use implementations::instance_thread::run;
use implementations::limit_messages::{first_line, panic_message, seconds};
use implementations::store_setup::{TICK, new_store, start_clock};
use structs::call_clock::CallClock;
use structs::runner::Runner;
use structs::runner_config::RunnerConfig;
use structs::shared::Shared;
use structs::stop::Stop;

pub use crate::api::{
    EditorCall, EditorReply, HostCall, InstanceConfig, InstanceRole, MessageKind, PluginMessage,
    WindowCall, WindowReply,
};
