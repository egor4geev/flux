use std::sync::Arc;

use flux_agent::AgentFactory;
use gpui::App;

use crate::flows::model::ai_builder::{AgentModelChoices, ModelChoice};
use crate::i18n::tr;

/// The agent the builder chats with: the user's default agent when enabled, otherwise the first
/// enabled one.
pub(crate) fn default_builder_factory(cx: &App) -> Option<Arc<dyn AgentFactory>> {
    let preferred = crate::base::agent_registry::default_factory(cx);
    let pref_id = preferred.descriptor().id.as_str().to_string();
    if crate::base::settings::agent_config(&pref_id, cx).enabled {
        return Some(preferred);
    }
    crate::base::agent_registry::enabled_factories(cx)
        .into_iter()
        .next()
}

/// Short display name for the default builder agent (`"Claude"`, `"Gemini"`, `"ChatGPT"`, …).
pub(crate) fn builder_agent_short_name(cx: &App) -> String {
    let Some(factory) = default_builder_factory(cx) else {
        return tr("AI").to_string();
    };
    factory.descriptor().name.clone()
}

/// The models and efforts of `agent_ids` from the agents' cached probes (Settings → Agents);
/// an agent never probed offers none. The `default` alias is left out: `null` already means the
/// agent's own settings.
pub(crate) fn collect_agent_model_choices(
    agent_ids: &[String],
    cx: &App,
) -> Vec<AgentModelChoices> {
    agent_ids
        .iter()
        .filter_map(|agent_id| {
            let config = crate::base::settings::agent_config(agent_id, cx);
            let state = crate::agents::cached_agent_state(agent_id, config.path.as_deref())?;
            Some(AgentModelChoices {
                agent_id: agent_id.clone(),
                models: state
                    .models
                    .iter()
                    .filter(|m| !m.disabled && m.id != "default")
                    .map(|m| ModelChoice {
                        id: m.id.clone(),
                        name: m.display_name.clone(),
                        efforts: m.efforts.iter().map(|e| e.id.clone()).collect(),
                    })
                    .collect(),
                efforts: state.efforts.iter().map(|e| e.id.clone()).collect(),
            })
        })
        .collect()
}
