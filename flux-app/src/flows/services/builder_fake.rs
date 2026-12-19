//! A deterministic builder agent for headless scenarios (`FLUX_FLOW_FAKE_AGENT=1`): the real
//! agent's descriptor and settings, a made-up conversation. Its first reply asks one clarifying
//! question; then it thinks, writes a short text and a valid ```flux-flow block, streamed in
//! small steps so the chat can be photographed mid-way. A message with «сломан» or "broken"
//! gets an invalid workflow (a cycle) — Flux's automatic report then gets a valid one.
//! `FLUX_FLOW_FAKE_STEP_MS` — the pause between streamed pieces (default 120 ms).

/// The structs, one per file.
mod structs {
    pub(super) mod fake_builder_factory;
    pub(super) mod fake_connection;
}
/// Methods, trait implementations and free functions.
mod implementations {
    pub(super) mod factory;
    mod fake_builder_factory;
    mod fake_connection;
    pub(super) mod replies;
}

pub(in crate::flows) use implementations::factory::wrap;
use implementations::replies::{script, step};
use structs::fake_builder_factory::FakeBuilderFactory;
use structs::fake_connection::FakeConnection;
