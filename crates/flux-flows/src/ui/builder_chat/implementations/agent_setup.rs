use std::path::PathBuf;
use std::sync::Arc;

use flux_agent::AgentFactory;
use gpui::App;

/// The builder's effort: «High» — enough for a workflow, minutes faster than «Max» — unless the
/// model has no effort levels.
pub(in crate::ui::builder_chat) fn builder_effort(
    agent_id: &str,
    model: Option<&str>,
    cx: &App,
) -> Option<String> {
    let config = flux_base::settings::agent_config(agent_id, cx);
    let no_levels = flux_agents::cached_agent_state(agent_id, config.path.as_deref())
        .and_then(|state| {
            let model = model?;
            state
                .models
                .into_iter()
                .find(|m| m.id == model)
                .map(|m| m.efforts.is_empty())
        })
        .unwrap_or(false);
    (!no_levels).then(|| "high".to_string())
}

/// The folder builder sessions run in: outside every project, so their records never show in a
/// project's session history.
pub(in crate::ui::builder_chat) fn builder_dir() -> PathBuf {
    let dir = std::env::temp_dir().join("flux-flow-builder");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

/// The agent the builder talks to: a deterministic fake in headless scenarios
/// (`FLUX_FLOW_FAKE_AGENT=1`), otherwise the `chosen` one, while it is on, or the default one.
pub(in crate::ui::builder_chat) fn builder_factory(
    chosen: Option<&str>,
    cx: &App,
) -> Option<Arc<dyn AgentFactory>> {
    let factory = flux_base::agent_registry::enabled_factories(cx)
        .into_iter()
        .find(|factory| Some(factory.descriptor().id.as_str()) == chosen)
        .or_else(|| crate::view::ai_builder::default_builder_factory(cx));
    #[cfg(feature = "scenario")]
    if std::env::var("FLUX_FLOW_FAKE_AGENT").as_deref() == Ok("1") {
        let inner = factory?;
        return Some(crate::view::builder_fake::wrap(inner));
    }
    factory
}
