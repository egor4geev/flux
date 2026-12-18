use flux_agent::config::SettingField;
use flux_agent::types::{AgentDescriptor, Capabilities};

/// Factory for Claude Code sessions, history, commit messages, and usage limits.
pub struct ClaudeFactory {
    pub(in crate::model::factory) descriptor: AgentDescriptor,
    pub(in crate::model::factory) capabilities: Capabilities,
    pub(in crate::model::factory) settings_schema: Vec<SettingField>,
}
