//! The multi-agent factory contract: [`AgentFactory`], [`AgentConnection`], [`AgentRegistry`],
//! and [`AgentEvent`].
//!
//! Adding a new agent to Flux means implementing [`AgentFactory`] and [`AgentConnection`] and
//! registering the factory in [`AgentRegistry`]. Windows, settings, commit panel, and the remote
//! plugin hub stay unchanged.

use std::sync::Arc;

pub use crate::api::{
    AgentConnection, AgentError, AgentEvent, AgentFactory, AgentStatus, AuthMethod,
    SessionStartOptions, TerminalCommand,
};

/// Ordered registry of all agent factories available in Flux.
#[derive(Default, Clone)]
pub struct AgentRegistry {
    factories: Vec<Arc<dyn AgentFactory>>,
}

impl AgentRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a factory, replacing any existing entry with the same [`AgentId`].
    ///
    /// [`AgentId`]: crate::AgentId
    pub fn register(&mut self, factory: Arc<dyn AgentFactory>) {
        let id = &factory.descriptor().id;
        if let Some(slot) = self
            .factories
            .iter_mut()
            .find(|existing| &existing.descriptor().id == id)
        {
            *slot = factory;
        } else {
            self.factories.push(factory);
        }
    }

    pub fn get(&self, id: &str) -> Option<&Arc<dyn AgentFactory>> {
        self.factories
            .iter()
            .find(|factory| factory.descriptor().id.as_str() == id)
    }

    pub fn all(&self) -> &[Arc<dyn AgentFactory>] {
        &self.factories
    }

    pub fn is_empty(&self) -> bool {
        self.factories.is_empty()
    }

    /// Returns the preferred default agent factory if registered, otherwise the first registered
    /// factory.
    pub fn default_factory(&self, preferred: Option<&str>) -> Option<&Arc<dyn AgentFactory>> {
        preferred
            .and_then(|id| self.get(id))
            .or_else(|| self.factories.first())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{AgentSettings, SettingField};
    use crate::region::RouteKey;
    use crate::types::{AgentDescriptor, AgentIcon, AgentId, Capabilities};
    use futures::channel::mpsc::UnboundedReceiver;

    struct DummyFactory {
        desc: AgentDescriptor,
        caps: Capabilities,
    }

    impl DummyFactory {
        fn new(id: &str, name: &str) -> Self {
            Self {
                desc: AgentDescriptor {
                    id: AgentId::from(id),
                    name: name.into(),
                    full_name: name.into(),
                    cli_label: format!("{name} CLI"),
                    icon: AgentIcon::Custom(id.into()),
                    brand_color: 0x4E8CF7,
                    process_names: vec![id.into()],
                    default_blocked_countries: vec!["RU".into()],
                    install_commands: vec![],
                    docs_url: None,
                },
                caps: Capabilities::default(),
            }
        }
    }

    impl AgentFactory for DummyFactory {
        fn descriptor(&self) -> &AgentDescriptor {
            &self.desc
        }

        fn capabilities(&self) -> &Capabilities {
            &self.caps
        }

        fn settings_schema(&self) -> &[SettingField] {
            &[]
        }

        fn probe(&self, _settings: &AgentSettings) -> AgentStatus {
            AgentStatus::Missing
        }

        fn effective_route(&self, settings: &AgentSettings) -> RouteKey {
            RouteKey::resolve(&settings.proxy, None)
        }

        fn login_command(&self, _settings: &AgentSettings) -> Option<TerminalCommand> {
            None
        }

        fn start_session(
            &self,
            _options: SessionStartOptions,
        ) -> Result<(Box<dyn AgentConnection>, UnboundedReceiver<AgentEvent>), AgentError> {
            Err(AgentError::NotInstalled)
        }
    }

    #[test]
    fn registry_preserves_order_and_resolves_default() {
        let mut reg = AgentRegistry::new();
        reg.register(Arc::new(DummyFactory::new("claude", "Claude")));
        reg.register(Arc::new(DummyFactory::new("gemini", "Gemini")));

        assert_eq!(reg.all().len(), 2);
        assert_eq!(
            reg.default_factory(None).unwrap().descriptor().id.as_str(),
            "claude"
        );
        assert_eq!(
            reg.default_factory(Some("gemini"))
                .unwrap()
                .descriptor()
                .id
                .as_str(),
            "gemini"
        );
        assert_eq!(
            reg.default_factory(Some("unknown"))
                .unwrap()
                .descriptor()
                .id
                .as_str(),
            "claude"
        );
    }
}
