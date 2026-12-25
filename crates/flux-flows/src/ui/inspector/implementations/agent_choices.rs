use flux_agent::EffortOption;
use gpui::App;

use crate::ui::inspector::AgentChoices;

impl AgentChoices {
    pub(in crate::ui::inspector) fn of(agent_id: &str, cx: &App) -> Self {
        let path = flux_base::settings::agent_config(agent_id, cx).path;
        let state = flux_agents::cached_agent_state(agent_id, path.as_deref());
        let models = state
            .as_ref()
            .map(|state| {
                state
                    .models
                    .iter()
                    .filter(|model| !model.disabled && model.id != "default")
                    .cloned()
                    .collect()
            })
            .unwrap_or_default();
        let mut efforts = state.map(|state| state.efforts).unwrap_or_default();
        if efforts.is_empty()
            && let Some(factory) = flux_base::agent_registry::factory(agent_id, cx)
        {
            efforts = factory.default_efforts();
        }
        Self { models, efforts }
    }

    /// The efforts of a model; of the agent, when the model is the settings' or unknown.
    pub(super) fn efforts_of(&self, model: Option<&str>) -> Vec<EffortOption> {
        model
            .and_then(|id| self.models.iter().find(|model| model.id == id))
            .map_or_else(|| self.efforts.clone(), |model| model.efforts.clone())
    }
}
