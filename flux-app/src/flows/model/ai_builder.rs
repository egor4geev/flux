//! AI workflow builder & editor ("Build with Claude / Gemini", ADR-045 Part 4).
//!
//! Serializes only the user's currently installed & enabled plugin catalog + built-in core blocks
//! into the builder chat's system prompt (`flows::view::builder_chat`), parses the proposed JSON strictly, and
//! enforces Flux security invariants in Rust before applying the workflow (never trusting LLM output
//! to enable `FullAutonomy`, `enabled = true`, or autonomous `git push`).

/// The enums, one per file.
mod enums {
    pub(super) mod ai_builder_mode;
}
/// The structs, one per file.
mod structs {
    pub(super) mod agent_model_choices;
    pub(super) mod member_zone;
    pub(super) mod model_choice;
}
/// Methods, trait implementations and free functions.
mod implementations {
    pub(super) mod agents;
    pub(super) mod blocks;
    pub(super) mod prompt;
    #[cfg(feature = "scenario")]
    pub(super) mod scenario_flow;
    pub(super) mod validation;
}

pub(crate) use enums::ai_builder_mode::AiBuilderMode;
pub(crate) use implementations::agents::{
    builder_agent_short_name, collect_agent_model_choices, default_builder_factory,
};
use implementations::blocks::extract_json_object;
pub(crate) use implementations::blocks::{FLOW_BLOCK_LANG, extract_flow_block};
pub(crate) use implementations::prompt::{
    build_builder_system_prompt, collect_available_catalog_summary,
};
#[cfg(feature = "scenario")]
pub(crate) use implementations::scenario_flow::fake_ai_build_flow;
pub(crate) use implementations::validation::parse_and_sanitize_ai_flow;
pub(crate) use structs::agent_model_choices::AgentModelChoices;
use structs::member_zone::MemberZone;
pub(crate) use structs::model_choice::ModelChoice;
