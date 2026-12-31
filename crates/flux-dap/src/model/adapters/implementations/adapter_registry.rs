use std::path::Path;

use crate::api::DebugAdapter;
use crate::model::adapters::{AdapterRegistry, built_in};

impl Default for AdapterRegistry {
    /// Flux's own.
    fn default() -> Self {
        Self {
            adapters: built_in(),
        }
    }
}

impl AdapterRegistry {
    /// With these too: each takes the place of the one with its id.
    pub fn with(mut self, adapters: impl IntoIterator<Item = DebugAdapter>) -> Self {
        for adapter in adapters {
            self.adapters.retain(|known| known.id != adapter.id);
            self.adapters.push(adapter);
        }
        self
    }

    pub fn all(&self) -> &[DebugAdapter] {
        &self.adapters
    }

    pub fn get(&self, id: &str) -> Option<&DebugAdapter> {
        self.adapters.iter().find(|adapter| adapter.id == id)
    }

    /// `id` is of one of Flux's own, whoever has changed it since.
    pub fn is_own(id: &str) -> bool {
        ["js-debug", "debugpy", "codelldb", "delve"].contains(&id)
    }

    /// The adapter whose breakpoints the file has: a plugin's or a project's before Flux's own.
    pub fn for_file(&self, path: &Path) -> Option<&DebugAdapter> {
        let extension = path.extension()?.to_str()?;
        self.adapters.iter().rev().find(|adapter| {
            let mut extensions = adapter.extensions.iter();
            extensions.any(|known| known.eq_ignore_ascii_case(extension))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::AdapterOrigin;

    fn id(registry: &AdapterRegistry, path: &str) -> Option<String> {
        let adapter = registry.for_file(Path::new(path))?;
        Some(adapter.id.clone())
    }

    #[test]
    fn files_have_the_adapter_of_their_language() {
        let registry = AdapterRegistry::default();
        assert_eq!(id(&registry, "/p/app.PY").as_deref(), Some("debugpy"));
        assert_eq!(id(&registry, "/p/App.vue").as_deref(), Some("js-debug"));
        assert_eq!(id(&registry, "/p/main.rs").as_deref(), Some("codelldb"));
        assert_eq!(id(&registry, "/p/main.go").as_deref(), Some("delve"));
        assert_eq!(id(&registry, "/p/README.md"), None);
        assert_eq!(id(&registry, "/p/Makefile"), None);
        assert!(
            registry
                .all()
                .iter()
                .all(|adapter| AdapterRegistry::is_own(&adapter.id))
        );
    }

    #[test]
    fn a_projects_adapter_takes_the_place_of_ours() {
        let own = DebugAdapter {
            command: "my-debugpy".into(),
            origin: AdapterOrigin::Project,
            ..AdapterRegistry::default().get("debugpy").unwrap().clone()
        };
        let count = AdapterRegistry::default().all().len();
        let registry = AdapterRegistry::default().with([own]);
        assert_eq!(registry.all().len(), count);
        assert_eq!(registry.get("debugpy").unwrap().command, "my-debugpy");
        let other = DebugAdapter {
            id: "pyrepl".into(),
            ..registry.get("debugpy").unwrap().clone()
        };
        let registry = registry.with([other]);
        assert_eq!(id(&registry, "/p/app.py").as_deref(), Some("pyrepl"));
    }
}
