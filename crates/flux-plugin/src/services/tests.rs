//! The runtime against a real component: the probe plugin (`tests/fixtures/probe`), built for
//! `wasm32-wasip2` by the first test that needs it (a test is skipped, with a note, when it can't
//! be built). Everything the plugins write goes into a temporary folder of this run.

/// The structs, one per file.
mod structs {
    pub(super) mod probe;
}
/// The tests, one file per part of the API, and the fixtures and methods they share.
mod implementations {
    /// API 0.12: looks, the chats open in the window, a text for a chat's field.
    mod api012;
    /// The API 0.3's new calls (part 10.3).
    mod api03;
    /// API 0.8 automations (triggers, source clamping, remote control, service tools) and API 0.9
    /// (scoped emits, targets, grants, private approvals).
    mod automation;
    /// Plugins built for the API 0.2 (part 10.3).
    mod compat;
    /// Frozen API 0.10 component (before agent images).
    mod compat010;
    /// Frozen API 0.11 component (before looks and large windows).
    mod compat011;
    /// Plugins built for the API 0.3 and 0.4 (FluxGram part 1).
    mod compat03;
    /// Plugins built for the API 0.5 (the bot, part 1).
    mod compat05;
    /// Plugins built for the API 0.6 (agents, part 4).
    mod compat06;
    /// Plugins built for the API 0.7 (automations, part 2).
    mod compat07;
    /// Plugins built for the API 0.8 (chat automations).
    mod compat08;
    /// Plugins built for the API 0.9 (offline media & vision).
    mod compat09;
    pub(super) mod fixtures;
    mod instance_basics;
    /// API 0.10: `media`, `emit-scoped-with-media`, `respond-with-images`,
    /// `conversation-transcript`.
    mod media;
    /// Requests and the plugin's server (part 8.2, agent A).
    mod net;
    pub(super) mod probe;
    /// Programs, timers, secrets, folders, the time limit (part 8.2, agent F).
    mod process;
    /// Claude for remote work and tasks between plugins (API 0.6, the bot's part 1).
    mod remote;
    /// The service, helpers and Claude's tools (API 0.5, FluxGram part 1).
    mod service;
}

pub(crate) use implementations::fixtures::probe_wasm;
pub(crate) use implementations::fixtures::remote_broadcast_lock;
pub(crate) use implementations::fixtures::scratch;
pub(crate) use implementations::fixtures::temp_dir;
pub(crate) use implementations::fixtures::unique_wasm;
use implementations::fixtures::{
    palette, plugin_folder, probe, probe_manifest, probe_with, start, start_as, start_in,
    unique_probe, with_argument,
};
use structs::probe::Probe;
