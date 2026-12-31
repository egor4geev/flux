use std::fs::File;
use std::io::{ErrorKind, Read};
use std::path::Path;

use flux_lsp::config::deep_merge;
use serde_json::Value;

use crate::api::{AdapterOrigin, DebugAdapter, DebugError, StartKind};
use crate::model::adapters::AdapterRegistry;
use crate::model::settings::{Document, Entry};

pub const DEBUG_CONFIG_REL_PATH: &str = ".flux/debug.toml";

/// A file larger than this isn't somebody's settings.
const MAX_BYTES: u64 = 1024 * 1024;

impl AdapterRegistry {
    /// With the adapters of the project in `root`; without its file, as it is.
    pub fn with_project(self, root: &Path) -> Result<Self, DebugError> {
        match read(&root.join(DEBUG_CONFIG_REL_PATH)).map_err(DebugError::Settings)? {
            Some(text) => self.with_settings(&text).map_err(DebugError::Settings),
            None => Ok(self),
        }
    }

    fn with_settings(self, text: &str) -> Result<Self, String> {
        let document: Document = toml::from_str(text).map_err(|error| {
            let before = error.span().and_then(|span| text.get(..span.start));
            match before.map(|before| before.matches('\n').count() + 1) {
                Some(line) => format!("{DEBUG_CONFIG_REL_PATH}:{line}: {}", error.message()),
                None => format!("{DEBUG_CONFIG_REL_PATH}: {}", error.message()),
            }
        })?;
        document
            .adapters
            .into_iter()
            .try_fold(self, |registry, entry| {
                let adapter = adapter(entry, &registry)
                    .map_err(|error| format!("{DEBUG_CONFIG_REL_PATH}: {error}"))?;
                Ok(registry.with([adapter]))
            })
    }
}

fn adapter(entry: Entry, registry: &AdapterRegistry) -> Result<DebugAdapter, String> {
    let id = entry.id.trim().to_string();
    if id.is_empty() {
        return Err("an adapter without an id".into());
    }
    let known = registry.get(&id).cloned();
    let Some(command) = (entry.command).or_else(|| known.as_ref().map(|it| it.command.clone()))
    else {
        return Err(format!("\"{id}\" has no command"));
    };
    let known = known.unwrap_or_else(|| DebugAdapter {
        id: id.clone(),
        name: id,
        languages: Vec::new(),
        programs: Vec::new(),
        extensions: Vec::new(),
        command: String::new(),
        args: Vec::new(),
        env: Default::default(),
        install: None,
        start: StartKind::Launch,
        arguments: Value::Null,
        origin: AdapterOrigin::Project,
    });
    let mut arguments = known.arguments;
    if let Some(over) = &entry.arguments {
        deep_merge(&mut arguments, over);
    }
    let without_dot = |names: Vec<String>| {
        let names = names.into_iter();
        names.map(|name| name.trim_start_matches('.').to_string())
    };
    Ok(DebugAdapter {
        id: known.id,
        name: entry.name.unwrap_or(known.name),
        languages: entry.languages.unwrap_or(known.languages),
        programs: entry.programs.unwrap_or(known.programs),
        extensions: match entry.extensions {
            Some(extensions) => without_dot(extensions).collect(),
            None => known.extensions,
        },
        // Its own command is not what Flux would install.
        install: known.install.filter(|_| command == known.command),
        command,
        args: entry.args.unwrap_or(known.args),
        env: entry.env.unwrap_or(known.env),
        start: match entry.attach {
            Some(true) => StartKind::Attach,
            Some(false) => StartKind::Launch,
            None => known.start,
        },
        arguments,
        origin: AdapterOrigin::Project,
    })
}

fn read(path: &Path) -> Result<Option<String>, String> {
    let said = |error: std::io::Error| format!("{DEBUG_CONFIG_REL_PATH}: {error}");
    match std::fs::metadata(path) {
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(said(error)),
        // Not a pipe either: reading one would wait for its writer.
        Ok(meta) if !meta.is_file() => {
            return Err(format!("{DEBUG_CONFIG_REL_PATH}: not a file"));
        }
        Ok(_) => {}
    }
    let mut text = String::new();
    let file = File::open(path).map_err(said)?;
    file.take(MAX_BYTES + 1)
        .read_to_string(&mut text)
        .map_err(said)?;
    if text.len() as u64 > MAX_BYTES {
        return Err(format!("{DEBUG_CONFIG_REL_PATH}: larger than 1 MiB"));
    }
    Ok(Some(text))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn the_examples_of_the_guide_are_read() {
        let guide = include_str!("../../../../../../docs/debugging.md");
        let blocks = guide.split("```toml\n").skip(1);
        let blocks: Vec<&str> = blocks.filter_map(|rest| rest.split("```").next()).collect();
        for block in &blocks {
            if block.contains("[[adapters]]") {
                let registry = AdapterRegistry::default().with_settings(block);
                assert!(registry.is_ok(), "{registry:?}");
            } else {
                let runs = flux_run::parse_toml(block).unwrap().configs;
                assert!(runs.iter().all(|run| run.debug.is_some()), "{block}");
            }
        }
        assert_eq!(blocks.len(), 3);
    }

    #[test]
    fn a_project_brings_an_adapter_of_its_own() {
        let registry = AdapterRegistry::default()
            .with_settings(
                r#"
[[adapters]]
id = "php"
name = "PHP · Xdebug"
programs = ["php"]
extensions = [".php"]
command = "node"
args = ["phpDebug.js", "--server={port}"]
arguments = { program = "{program}", args = "{args}" }
"#,
            )
            .unwrap();
        let php = registry.get("php").unwrap();
        assert_eq!(
            (php.command.as_str(), &php.origin),
            ("node", &AdapterOrigin::Project)
        );
        assert_eq!(php.arguments["program"], json!("{program}"));
        let file = registry.for_file(Path::new("/p/index.php")).unwrap();
        assert_eq!(file.id, "php");
    }

    #[test]
    fn a_known_adapter_is_changed_in_what_the_project_says() {
        let ours = DebugAdapter {
            arguments: json!({ "justMyCode": true, "cwd": "{cwd}" }),
            ..AdapterRegistry::default().get("debugpy").unwrap().clone()
        };
        let registry = AdapterRegistry::default().with([ours.clone()]);
        let registry = registry
            .with_settings("[[adapters]]\nid = \"debugpy\"\narguments = { justMyCode = false }")
            .unwrap();
        let changed = registry.get("debugpy").unwrap();
        assert_eq!(
            changed.arguments,
            json!({ "justMyCode": false, "cwd": "{cwd}" })
        );
        assert_eq!(changed.command, ours.command);
        assert_eq!(changed.extensions, ours.extensions);
    }

    #[test]
    fn what_is_wrong_is_said_with_its_place() {
        let error = |text: &str| {
            let registry = AdapterRegistry::default().with_settings(text);
            registry.unwrap_err()
        };
        let unknown = error("[[adapters]]\nid = \"php\"\ncomand = \"node\"");
        assert!(unknown.starts_with(".flux/debug.toml:3: "), "{unknown}");
        let none = error("[[adapters]]\nid = \"php\"");
        assert_eq!(none, ".flux/debug.toml: \"php\" has no command");
        assert!(error("[[adapters]]\nid = \" \"").ends_with("without an id"));
    }

    #[test]
    fn a_project_without_the_file_has_what_flux_has() {
        let root = std::env::temp_dir().join("flux-dap-no-such-project");
        let registry = AdapterRegistry::default().with_project(&root).unwrap();
        assert_eq!(registry, AdapterRegistry::default());
    }
}
