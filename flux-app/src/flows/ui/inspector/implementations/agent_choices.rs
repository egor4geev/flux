use gpui::App;

use crate::flows::ui::inspector::AgentChoices;

impl AgentChoices {
    pub(in crate::flows::ui::inspector) fn of(agent_id: &str, cx: &App) -> Self {
        let path = crate::base::settings::agent_config(agent_id, cx).path;
        let state = crate::agents::cached_agent_state(agent_id, path.as_deref());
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
            && let Some(factory) = crate::base::agent_registry::factory(agent_id, cx)
        {
            efforts = factory.default_efforts();
        }
        Self { models, efforts }
    }
}
