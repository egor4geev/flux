//! The agents turned on in the settings.

use std::sync::Arc;

use flux_agent::AgentFactory;
use gpui::App;

use crate::base::model::agent_registry::{agent_settings, all_factories};

/// Returns all factories currently enabled in Settings → Agents.
pub fn enabled_factories(cx: &App) -> Vec<Arc<dyn AgentFactory>> {
    all_factories(cx)
        .into_iter()
        .filter(|f| agent_settings(f.descriptor().id.as_str(), cx).enabled)
        .collect()
}

/// Whether at least one registered agent is enabled in Settings → Agents.
pub fn has_enabled_agent(cx: &App) -> bool {
    !enabled_factories(cx).is_empty()
}
